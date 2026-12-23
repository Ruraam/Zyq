//! Deterministic recursive-descent parser for the consolidated grammar.
//!
//! Precedence follows specification §3 exactly: `additive` combines
//! products, `product` combines pipe expressions, and a pipe applies its
//! stages to a whole range source.

use crate::ast::{
    AssignTarget, BinOp, Block, ElseBranch, Expr, ExprKind, FuncBody, IterBody, Program, ReduceOp,
    Stmt, StmtKind, StringPiece, UnaryOp,
};
use crate::diagnostic::{codes, Diagnostic};
use crate::lexer::{tokenize, tokenize_range, StrPart, Token, TokenKind};
use crate::span::Span;

const MAX_DEPTH: usize = 128;

/// Names whose arguments are function-forming positions (§5).
const HIGHER_ORDER: &[&str] = &[
    "map",
    "filter",
    "fold",
    "group_by",
    "any",
    "all",
    "sort_by",
    "find_first",
];

#[derive(Clone, Debug)]
struct Group {
    span: Span,
    barrier: bool,
    saw_underscore: bool,
    saw_numbered: bool,
    max_index: usize,
    indices: Vec<usize>,
}

impl Group {
    fn forming(span: Span) -> Self {
        Self {
            span,
            barrier: false,
            saw_underscore: false,
            saw_numbered: false,
            max_index: 0,
            indices: Vec::new(),
        }
    }

    fn barrier(span: Span) -> Self {
        Self {
            barrier: true,
            ..Self::forming(span)
        }
    }

    fn has_placeholders(&self) -> bool {
        self.saw_underscore || self.saw_numbered
    }
}

pub struct Parser<'a> {
    toks: &'a [Token],
    pos: usize,
    src: &'a str,
    depth: usize,
    forming: bool,
    groups: Vec<Group>,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str, toks: &'a [Token]) -> Self {
        Self {
            toks,
            pos: 0,
            src,
            depth: 0,
            forming: false,
            groups: Vec::new(),
        }
    }

    /// Parses a complete program from source text.
    pub fn parse_program(src: &str) -> Result<Program, Diagnostic> {
        let toks = tokenize(src)?;
        Parser::new(src, &toks).program()
    }

    /// Parses a single expression (test helper), requiring end of input.
    pub fn parse_expression(src: &str) -> Result<Expr, Diagnostic> {
        let toks = tokenize(src)?;
        let mut parser = Parser::new(src, &toks);
        parser.skip_newlines();
        let expr = parser.parse_expr()?;
        parser.skip_newlines();
        if !parser.at_eof() {
            return Err(parser.err(
                codes::SYNTAX,
                "unexpected token after expression",
                parser.peek().span,
            ));
        }
        Ok(expr)
    }

    // -- token helpers ------------------------------------------------------

    fn peek(&self) -> &Token {
        let last = self.toks.len().saturating_sub(1);
        &self.toks[self.pos.min(last)]
    }

    fn peek_at(&self, n: usize) -> &Token {
        let last = self.toks.len().saturating_sub(1);
        &self.toks[(self.pos + n).min(last)]
    }

    fn at(&self, kind: &TokenKind) -> bool {
        std::mem::discriminant(&self.peek().kind) == std::mem::discriminant(kind)
    }

    fn at_eof(&self) -> bool {
        self.at(&TokenKind::Eof)
    }

    fn bump(&mut self) -> Token {
        let tok = self.peek().clone();
        if self.pos + 1 < self.toks.len() {
            self.pos += 1;
        }
        tok
    }

    fn expect(&mut self, kind: &TokenKind, what: &str) -> Result<Token, Diagnostic> {
        if self.at(kind) {
            Ok(self.bump())
        } else {
            Err(self.err(
                codes::SYNTAX,
                format!("expected {what}, found {}", self.peek().kind.describe()),
                self.peek().span,
            ))
        }
    }

    fn expect_ident(&mut self) -> Result<(String, Span), Diagnostic> {
        if let TokenKind::Ident(name) = &self.peek().kind {
            let name = name.clone();
            let span = self.peek().span;
            self.bump();
            Ok((name, span))
        } else {
            Err(self.err(codes::SYNTAX, "expected an identifier", self.peek().span))
        }
    }

    fn skip_newlines(&mut self) {
        while self.at(&TokenKind::Newline) {
            self.bump();
        }
    }

    fn skip_separators(&mut self) {
        while self.at(&TokenKind::Newline) || self.at(&TokenKind::Semicolon) {
            self.bump();
        }
    }

    fn err(&self, code: &'static str, message: impl Into<String>, span: Span) -> Diagnostic {
        Diagnostic::syntax(code, message, span)
    }

    /// Shared recursion budget for every nested construct (expressions,
    /// unary chains, blocks, statements, else-if, interpolations).
    fn enter_depth(&mut self, span: Span) -> Result<(), Diagnostic> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            self.depth -= 1;
            return Err(self.err(
                codes::SYNTAX,
                format!("syntax nesting is too deep (limit {MAX_DEPTH})"),
                span,
            ));
        }
        Ok(())
    }

    fn leave_depth(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    // -- statements --------------------------------------------------------

    fn program(mut self) -> Result<Program, Diagnostic> {
        self.skip_separators();
        let mut stmts = Vec::new();
        while !self.at_eof() {
            stmts.push(self.parse_statement()?);
            self.require_separator(false)?;
            self.skip_separators();
        }
        Ok(Program { stmts })
    }

    fn require_separator(&self, in_block: bool) -> Result<(), Diagnostic> {
        if self.at_eof()
            || self.at(&TokenKind::Newline)
            || self.at(&TokenKind::Semicolon)
            || (in_block && self.at(&TokenKind::RBrace))
        {
            Ok(())
        } else {
            Err(self.err(
                codes::SYNTAX,
                "expected a separator (newline or `;`) between statements",
                self.peek().span,
            ))
        }
    }

    fn parse_block(&mut self) -> Result<Block, Diagnostic> {
        self.enter_depth(self.peek().span)?;
        let result = self.parse_block_inner();
        self.leave_depth();
        result
    }

    fn parse_block_inner(&mut self) -> Result<Block, Diagnostic> {
        let l = self.expect(&TokenKind::LBrace, "`{`")?;
        let saved_forming = std::mem::replace(&mut self.forming, false);
        self.groups.push(Group::barrier(l.span));
        let result = self.parse_block_body(l);
        self.groups.pop();
        self.forming = saved_forming;
        result
    }

    fn parse_block_body(&mut self, l: Token) -> Result<Block, Diagnostic> {
        self.skip_separators();
        let mut stmts = Vec::new();
        while !self.at(&TokenKind::RBrace) {
            if self.at_eof() {
                return Err(self.err(codes::SYNTAX, "unterminated block, expected `}`", l.span));
            }
            stmts.push(self.parse_statement()?);
            self.require_separator(true)?;
            self.skip_separators();
        }
        let r = self.bump(); // `}`
        Ok(Block {
            stmts,
            span: l.span.merge(r.span),
        })
    }

    fn parse_statement(&mut self) -> Result<Stmt, Diagnostic> {
        self.enter_depth(self.peek().span)?;
        let result = self.parse_statement_inner();
        self.leave_depth();
        result
    }

    fn parse_statement_inner(&mut self) -> Result<Stmt, Diagnostic> {
        if self.at(&TokenKind::Gt) {
            return self.parse_emit();
        }
        if self.at(&TokenKind::Const) || self.at(&TokenKind::Local) {
            return self.parse_declaration();
        }
        if self.at(&TokenKind::If) {
            return self.parse_if_statement();
        }
        if self.at(&TokenKind::While) {
            return self.parse_while();
        }
        if self.at(&TokenKind::Return) {
            return self.parse_return();
        }
        if self.at(&TokenKind::Break) || self.at(&TokenKind::Continue) {
            let tok = self.bump();
            let kind = if matches!(tok.kind, TokenKind::Break) {
                StmtKind::Break
            } else {
                StmtKind::Continue
            };
            return Ok(Stmt {
                kind,
                span: tok.span,
            });
        }
        if self.at(&TokenKind::LBrace) {
            let block = self.parse_block()?;
            let span = block.span;
            return Ok(Stmt {
                kind: StmtKind::Expr(Expr::new(ExprKind::Block(block), span)),
                span,
            });
        }
        if matches!(self.peek().kind, TokenKind::Ident(_))
            && matches!(self.peek_at(1).kind, TokenKind::Colon)
        {
            return self.parse_iteration();
        }
        self.parse_assignment_or_expr()
    }

    fn parse_emit(&mut self) -> Result<Stmt, Diagnostic> {
        let gt = self.bump();
        self.skip_newlines();
        let mut exprs = vec![self.parse_expr()?];
        while self.at(&TokenKind::Comma) {
            self.bump();
            self.skip_newlines();
            exprs.push(self.parse_expr()?);
        }
        let span = gt
            .span
            .merge(exprs.last().map(|e| e.span).unwrap_or(gt.span));
        Ok(Stmt {
            kind: StmtKind::Emit(exprs),
            span,
        })
    }

    fn parse_declaration(&mut self) -> Result<Stmt, Diagnostic> {
        let kw = self.bump();
        let is_const = matches!(kw.kind, TokenKind::Const);
        let (name, _) = self.expect_ident()?;
        self.expect(&TokenKind::Assign, "`=`")?;
        self.skip_newlines();
        let value = self.parse_expr_forming(true)?;
        let span = kw.span.merge(value.span);
        let kind = if is_const {
            StmtKind::Const { name, value }
        } else {
            StmtKind::Local { name, value }
        };
        Ok(Stmt { kind, span })
    }

    fn parse_if_statement(&mut self) -> Result<Stmt, Diagnostic> {
        self.enter_depth(self.peek().span)?;
        let result = self.parse_if_statement_inner();
        self.leave_depth();
        result
    }

    fn parse_if_statement_inner(&mut self) -> Result<Stmt, Diagnostic> {
        let if_tok = self.bump();
        self.skip_newlines();
        let cond = self.parse_expr()?;
        self.skip_newlines();
        let then_block = self.parse_block()?;
        let save = self.pos;
        self.skip_newlines();
        let else_branch = if self.at(&TokenKind::Else) {
            self.bump();
            self.skip_newlines();
            if self.at(&TokenKind::If) {
                Some(ElseBranch::If(Box::new(self.parse_if_statement()?)))
            } else {
                Some(ElseBranch::Block(self.parse_block()?))
            }
        } else {
            self.pos = save;
            None
        };
        let end = match &else_branch {
            Some(ElseBranch::Block(b)) => b.span,
            Some(ElseBranch::If(s)) => s.span,
            None => then_block.span,
        };
        Ok(Stmt {
            kind: StmtKind::If {
                cond,
                then_block,
                else_branch,
            },
            span: if_tok.span.merge(end),
        })
    }

    fn parse_while(&mut self) -> Result<Stmt, Diagnostic> {
        let tok = self.bump();
        self.skip_newlines();
        let cond = self.parse_expr()?;
        self.skip_newlines();
        let body = self.parse_block()?;
        let span = tok.span.merge(body.span);
        Ok(Stmt {
            kind: StmtKind::While { cond, body },
            span,
        })
    }

    fn parse_return(&mut self) -> Result<Stmt, Diagnostic> {
        let tok = self.bump();
        let ends = self.at(&TokenKind::Newline)
            || self.at(&TokenKind::Semicolon)
            || self.at(&TokenKind::RBrace)
            || self.at_eof();
        if ends {
            return Ok(Stmt {
                kind: StmtKind::Return(None),
                span: tok.span,
            });
        }
        let value = self.parse_expr_forming(true)?;
        let span = tok.span.merge(value.span);
        Ok(Stmt {
            kind: StmtKind::Return(Some(value)),
            span,
        })
    }

    fn parse_iteration(&mut self) -> Result<Stmt, Diagnostic> {
        let (var, var_span) = self.expect_ident()?;
        self.expect(&TokenKind::Colon, "`:`")?;
        self.skip_newlines();
        let source = self.parse_pipe_expr()?;
        self.skip_newlines();
        let body = if self.at(&TokenKind::LBrace) {
            IterBody::Block(self.parse_block()?)
        } else {
            IterBody::Stmt(Box::new(self.parse_statement()?))
        };
        let end = match &body {
            IterBody::Block(b) => b.span,
            IterBody::Stmt(s) => s.span,
        };
        Ok(Stmt {
            kind: StmtKind::Iter { var, source, body },
            span: var_span.merge(end),
        })
    }

    fn parse_assignment_or_expr(&mut self) -> Result<Stmt, Diagnostic> {
        let lhs = self.parse_expr()?;
        if !self.at(&TokenKind::Assign) {
            let span = lhs.span;
            return Ok(Stmt {
                kind: StmtKind::Expr(lhs),
                span,
            });
        }
        self.bump(); // `=`
        self.skip_newlines();

        if let ExprKind::Call { callee, args } = &lhs.kind {
            if let ExprKind::Ident(name) = &callee.kind {
                let params: Option<Vec<String>> = args
                    .iter()
                    .map(|a| match &a.kind {
                        ExprKind::Ident(p) => Some(p.clone()),
                        _ => None,
                    })
                    .collect();
                if let Some(params) = params {
                    let body = if self.at(&TokenKind::LBrace) {
                        FuncBody::Block(self.parse_block()?)
                    } else {
                        FuncBody::Expr(Box::new(self.parse_expr_forming(true)?))
                    };
                    let end = match &body {
                        FuncBody::Block(b) => b.span,
                        FuncBody::Expr(e) => e.span,
                    };
                    return Ok(Stmt {
                        kind: StmtKind::FuncDecl {
                            name: name.clone(),
                            params,
                            body,
                        },
                        span: lhs.span.merge(end),
                    });
                }
            }
        }

        let value = self.parse_expr_forming(true)?;
        let target = match lhs.kind {
            ExprKind::Ident(name) => AssignTarget::Name(name),
            ExprKind::Index { base, index } => AssignTarget::Index {
                base: *base,
                index: *index,
            },
            _ => {
                return Err(self.err(codes::SYNTAX, "invalid assignment target", lhs.span));
            }
        };
        let span = lhs.span.merge(value.span);
        Ok(Stmt {
            kind: StmtKind::Assign { target, value },
            span,
        })
    }

    // -- expressions -------------------------------------------------------

    fn parse_expr(&mut self) -> Result<Expr, Diagnostic> {
        self.enter_depth(self.peek().span)?;
        let result = self.parse_coalesce();
        self.leave_depth();
        result
    }

    fn parse_expr_forming(&mut self, forming: bool) -> Result<Expr, Diagnostic> {
        let saved = std::mem::replace(&mut self.forming, forming);
        let result = self.parse_expr();
        self.forming = saved;
        result
    }

    fn parse_coalesce(&mut self) -> Result<Expr, Diagnostic> {
        let lhs = self.parse_logic_or()?;
        if self.at(&TokenKind::Coalesce) {
            let op_tok = self.bump();
            self.skip_newlines();
            let rhs = self.parse_coalesce()?;
            let span = lhs.span.merge(rhs.span);
            return Ok(Expr::new(
                ExprKind::Binary {
                    op: BinOp::Coalesce,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                    op_span: op_tok.span,
                },
                span,
            ));
        }
        Ok(lhs)
    }

    fn parse_logic_or(&mut self) -> Result<Expr, Diagnostic> {
        let mut lhs = self.parse_logic_and()?;
        while self.at(&TokenKind::Or) {
            let op_tok = self.bump();
            self.skip_newlines();
            let rhs = self.parse_logic_and()?;
            let span = lhs.span.merge(rhs.span);
            lhs = Expr::new(
                ExprKind::Binary {
                    op: BinOp::Or,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                    op_span: op_tok.span,
                },
                span,
            );
        }
        Ok(lhs)
    }

    fn parse_logic_and(&mut self) -> Result<Expr, Diagnostic> {
        let mut lhs = self.parse_comparison()?;
        while self.at(&TokenKind::And) {
            let op_tok = self.bump();
            self.skip_newlines();
            let rhs = self.parse_comparison()?;
            let span = lhs.span.merge(rhs.span);
            lhs = Expr::new(
                ExprKind::Binary {
                    op: BinOp::And,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                    op_span: op_tok.span,
                },
                span,
            );
        }
        Ok(lhs)
    }

    fn comparison_op(&self) -> Option<BinOp> {
        match self.peek().kind {
            TokenKind::EqEq => Some(BinOp::Eq),
            TokenKind::NotEq => Some(BinOp::Ne),
            TokenKind::Lt => Some(BinOp::Lt),
            TokenKind::Le => Some(BinOp::Le),
            TokenKind::Gt => Some(BinOp::Gt),
            TokenKind::Ge => Some(BinOp::Ge),
            TokenKind::In => Some(BinOp::In),
            _ => None,
        }
    }

    fn parse_comparison(&mut self) -> Result<Expr, Diagnostic> {
        let lhs = self.parse_additive()?;
        if let Some(op) = self.comparison_op() {
            let op_tok = self.bump();
            self.skip_newlines();
            let rhs = self.parse_additive()?;
            if self.comparison_op().is_some() {
                return Err(self.err(
                    codes::SYNTAX,
                    "comparison operators are not associative; add parentheses",
                    self.peek().span,
                ));
            }
            let span = lhs.span.merge(rhs.span);
            return Ok(Expr::new(
                ExprKind::Binary {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                    op_span: op_tok.span,
                },
                span,
            ));
        }
        Ok(lhs)
    }

    fn parse_additive(&mut self) -> Result<Expr, Diagnostic> {
        let mut lhs = self.parse_product()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Plus => BinOp::Add,
                TokenKind::Minus => BinOp::Sub,
                _ => break,
            };
            let op_tok = self.bump();
            self.skip_newlines();
            let rhs = self.parse_product()?;
            let span = lhs.span.merge(rhs.span);
            lhs = Expr::new(
                ExprKind::Binary {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                    op_span: op_tok.span,
                },
                span,
            );
        }
        Ok(lhs)
    }

    fn parse_product(&mut self) -> Result<Expr, Diagnostic> {
        let mut lhs = self.parse_pipe_expr()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Star => BinOp::Mul,
                TokenKind::Slash => BinOp::Div,
                TokenKind::SlashSlash => BinOp::FloorDiv,
                TokenKind::Percent => BinOp::Mod,
                _ => break,
            };
            let op_tok = self.bump();
            self.skip_newlines();
            let rhs = self.parse_pipe_expr()?;
            let span = lhs.span.merge(rhs.span);
            lhs = Expr::new(
                ExprKind::Binary {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                    op_span: op_tok.span,
                },
                span,
            );
        }
        Ok(lhs)
    }

    fn parse_pipe_expr(&mut self) -> Result<Expr, Diagnostic> {
        let mut lhs = self.parse_range_expr()?;
        loop {
            let filter = match self.peek().kind {
                TokenKind::Pipe => false,
                TokenKind::PipeFilter => true,
                _ => break,
            };
            self.bump();
            self.skip_newlines();
            let stage = self.parse_pipe_stage()?;
            let span = lhs.span.merge(stage.span);
            lhs = Expr::new(
                ExprKind::Pipe {
                    source: Box::new(lhs),
                    stage: Box::new(stage),
                    filter,
                },
                span,
            );
        }
        Ok(lhs)
    }

    fn parse_range_expr(&mut self) -> Result<Expr, Diagnostic> {
        // A range source is arithmetic only when a range operator is really
        // ahead at this nesting level: `1+1..10+1` has arithmetic bounds,
        // while `a|f*2+1` must keep ordinary precedence after the pipe.
        if !self.range_ahead() {
            return self.parse_unary();
        }
        let start = self.parse_bound_expr()?;
        if !self.at(&TokenKind::DotDot) {
            return Ok(start);
        }
        self.bump();
        self.skip_newlines();
        let end = self.parse_bound_expr()?;
        let step = if self.at(&TokenKind::DotDot) {
            self.bump();
            self.skip_newlines();
            Some(Box::new(self.parse_bound_expr()?))
        } else {
            None
        };
        let span = match &step {
            Some(step) => start.span.merge(step.span),
            None => start.span.merge(end.span),
        };
        Ok(Expr::new(
            ExprKind::Range {
                start: Box::new(start),
                end: Box::new(end),
                step,
            },
            span,
        ))
    }

    /// Whether a `..` occurs ahead at the current nesting level, before the
    /// current expression ends.
    fn range_ahead(&self) -> bool {
        let mut depth = 0usize;
        let mut previous: Option<&TokenKind> = None;
        let mut index = self.pos;
        while let Some(token) = self.toks.get(index) {
            match &token.kind {
                TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => {
                    depth += 1;
                    previous = Some(&token.kind);
                }
                TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace => {
                    if depth == 0 {
                        return false;
                    }
                    depth -= 1;
                    previous = Some(&token.kind);
                }
                TokenKind::DotDot if depth == 0 => return true,
                TokenKind::Newline if depth == 0 => {
                    let continues = previous.map(continuation_after).unwrap_or(false);
                    if !continues {
                        return false;
                    }
                    previous = None;
                }
                kind if depth == 0 => {
                    match kind {
                        TokenKind::Pipe
                        | TokenKind::PipeFilter
                        | TokenKind::Comma
                        | TokenKind::Semicolon
                        | TokenKind::Eof
                        | TokenKind::Colon
                        | TokenKind::Assign
                        | TokenKind::Arrow
                        | TokenKind::Coalesce
                        | TokenKind::And
                        | TokenKind::Or
                        | TokenKind::EqEq
                        | TokenKind::NotEq
                        | TokenKind::Lt
                        | TokenKind::Le
                        | TokenKind::Gt
                        | TokenKind::Ge
                        | TokenKind::In => return false,
                        _ => {}
                    }
                    previous = Some(kind);
                }
                _ => {}
            }
            index += 1;
        }
        false
    }

    fn parse_bound_expr(&mut self) -> Result<Expr, Diagnostic> {
        let mut lhs = self.parse_bound_product()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Plus => BinOp::Add,
                TokenKind::Minus => BinOp::Sub,
                _ => break,
            };
            let op_tok = self.bump();
            self.skip_newlines();
            let rhs = self.parse_bound_product()?;
            let span = lhs.span.merge(rhs.span);
            lhs = Expr::new(
                ExprKind::Binary {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                    op_span: op_tok.span,
                },
                span,
            );
        }
        Ok(lhs)
    }

    fn parse_bound_product(&mut self) -> Result<Expr, Diagnostic> {
        let mut lhs = self.parse_unary()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Star => BinOp::Mul,
                TokenKind::Slash => BinOp::Div,
                TokenKind::SlashSlash => BinOp::FloorDiv,
                TokenKind::Percent => BinOp::Mod,
                _ => break,
            };
            let op_tok = self.bump();
            self.skip_newlines();
            let rhs = self.parse_unary()?;
            let span = lhs.span.merge(rhs.span);
            lhs = Expr::new(
                ExprKind::Binary {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                    op_span: op_tok.span,
                },
                span,
            );
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<Expr, Diagnostic> {
        self.enter_depth(self.peek().span)?;
        let result = self.parse_unary_inner();
        self.leave_depth();
        result
    }

    fn parse_unary_inner(&mut self) -> Result<Expr, Diagnostic> {
        match self.peek().kind {
            TokenKind::Minus => {
                let minus = self.peek().span;
                // 2^63 is accepted only directly under unary minus (i64::MIN).
                if let TokenKind::Int(n) = self.peek_at(1).kind {
                    if n == (1u128 << 63) {
                        self.bump();
                        let lit = self.bump();
                        return Ok(Expr::new(ExprKind::IntLit(i64::MIN), minus.merge(lit.span)));
                    }
                }
                self.bump();
                let operand = self.parse_unary()?;
                let span = minus.merge(operand.span);
                Ok(Expr::new(
                    ExprKind::Unary {
                        op: UnaryOp::Neg,
                        operand: Box::new(operand),
                    },
                    span,
                ))
            }
            TokenKind::Not | TokenKind::Bang => {
                let tok = self.bump();
                let operand = self.parse_unary()?;
                let span = tok.span.merge(operand.span);
                Ok(Expr::new(
                    ExprKind::Unary {
                        op: UnaryOp::Not,
                        operand: Box::new(operand),
                    },
                    span,
                ))
            }
            TokenKind::PlusSlash | TokenKind::StarSlash => {
                let tok = self.bump();
                let op = if matches!(tok.kind, TokenKind::PlusSlash) {
                    ReduceOp::Sum
                } else {
                    ReduceOp::Product
                };
                let operand = self.parse_power()?;
                let span = tok.span.merge(operand.span);
                Ok(Expr::new(
                    ExprKind::Reduction {
                        op,
                        operand: Box::new(operand),
                    },
                    span,
                ))
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> Result<Expr, Diagnostic> {
        let base = self.parse_postfix()?;
        if self.at(&TokenKind::Caret) {
            let op_tok = self.bump();
            self.skip_newlines();
            let rhs = self.parse_unary()?;
            let span = base.span.merge(rhs.span);
            return Ok(Expr::new(
                ExprKind::Binary {
                    op: BinOp::Pow,
                    lhs: Box::new(base),
                    rhs: Box::new(rhs),
                    op_span: op_tok.span,
                },
                span,
            ));
        }
        Ok(base)
    }

    fn parse_postfix(&mut self) -> Result<Expr, Diagnostic> {
        let mut expr = self.parse_primary()?;
        loop {
            if self.at(&TokenKind::LParen) {
                let higher_order = matches!(
                    &expr.kind,
                    ExprKind::Ident(name) if HIGHER_ORDER.contains(&name.as_str())
                );
                let l = self.bump();
                self.skip_newlines();
                let mut args = Vec::new();
                if !self.at(&TokenKind::RParen) {
                    loop {
                        let saved = self.forming;
                        if higher_order {
                            self.forming = true;
                        }
                        let arg = self.parse_expr();
                        self.forming = saved;
                        args.push(arg?);
                        self.skip_newlines();
                        if self.at(&TokenKind::Comma) {
                            self.bump();
                            self.skip_newlines();
                        } else {
                            break;
                        }
                    }
                }
                let r = self.expect(&TokenKind::RParen, "`)`")?;
                let span = expr.span.merge(l.span).merge(r.span);
                expr = Expr::new(
                    ExprKind::Call {
                        callee: Box::new(expr),
                        args,
                    },
                    span,
                );
            } else if self.at(&TokenKind::LBracket) {
                expr = self.parse_index_suffix(expr)?;
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_index_suffix(&mut self, base: Expr) -> Result<Expr, Diagnostic> {
        let base_span = base.span;
        self.expect(&TokenKind::LBracket, "`[`")?;
        self.skip_newlines();
        let index = self.parse_expr()?;
        self.skip_newlines();
        let r = self.expect(&TokenKind::RBracket, "`]`")?;
        Ok(Expr::new(
            ExprKind::Index {
                base: Box::new(base),
                index: Box::new(index),
            },
            base_span.merge(r.span),
        ))
    }

    fn parse_primary(&mut self) -> Result<Expr, Diagnostic> {
        match self.peek().kind.clone() {
            TokenKind::Int(n) => {
                let tok = self.bump();
                if n > i64::MAX as u128 {
                    return Err(self.err(
                        codes::LITERAL,
                        "integer literal does not fit in a 64-bit signed integer",
                        tok.span,
                    ));
                }
                Ok(Expr::new(ExprKind::IntLit(n as i64), tok.span))
            }
            TokenKind::Float(f) => {
                let tok = self.bump();
                Ok(Expr::new(ExprKind::FloatLit(f), tok.span))
            }
            TokenKind::Str(parts) => {
                let tok = self.bump();
                let mut pieces = Vec::new();
                for part in parts {
                    match part {
                        StrPart::Text(text) => pieces.push(StringPiece::Text(text)),
                        StrPart::Expr(span) => {
                            pieces.push(StringPiece::Expr(self.parse_interpolation(span)?));
                        }
                    }
                }
                Ok(Expr::new(ExprKind::StrLit(pieces), tok.span))
            }
            TokenKind::True | TokenKind::False => {
                let tok = self.bump();
                let value = matches!(tok.kind, TokenKind::True);
                Ok(Expr::new(ExprKind::BoolLit(value), tok.span))
            }
            TokenKind::NoneLit => {
                let tok = self.bump();
                Ok(Expr::new(ExprKind::NoneLit, tok.span))
            }
            TokenKind::Ident(name) => {
                let tok = self.bump();
                if self.at(&TokenKind::Arrow) {
                    return self.parse_lambda_body(vec![name], tok.span);
                }
                Ok(Expr::new(ExprKind::Ident(name), tok.span))
            }
            TokenKind::Placeholder(idx) => {
                let tok = self.bump();
                self.placeholder(idx, tok.span)
            }
            TokenKind::LParen => {
                if self.lookahead_lambda() {
                    let l = self.bump();
                    let params = self.parse_lambda_params()?;
                    let r = self.expect(&TokenKind::RParen, "`)`")?;
                    self.parse_lambda_body(params, l.span.merge(r.span))
                } else {
                    self.parse_paren_group()
                }
            }
            TokenKind::LBracket => self.parse_list(),
            TokenKind::LBrace => self.parse_dict(),
            TokenKind::If => self.parse_if_expr(),
            _ => Err(self.err(codes::SYNTAX, "expected an expression", self.peek().span)),
        }
    }

    fn parse_interpolation(&self, span: Span) -> Result<Expr, Diagnostic> {
        let toks = tokenize_range(self.src, span)?;
        let mut sub = Parser::new(self.src, &toks);
        // Interpolations share the outer parser's recursion budget.
        sub.depth = self.depth;
        sub.skip_newlines();
        let expr = sub.parse_expr()?;
        sub.skip_newlines();
        if !sub.at_eof() {
            return Err(sub.err(
                codes::SYNTAX,
                "unexpected token in string interpolation",
                sub.peek().span,
            ));
        }
        Ok(expr)
    }

    fn parse_list(&mut self) -> Result<Expr, Diagnostic> {
        let l = self.bump();
        self.skip_newlines();
        let mut items = Vec::new();
        if !self.at(&TokenKind::RBracket) {
            loop {
                items.push(self.parse_expr()?);
                self.skip_newlines();
                if self.at(&TokenKind::Comma) {
                    self.bump();
                    self.skip_newlines();
                    if self.at(&TokenKind::RBracket) {
                        break;
                    }
                } else {
                    break;
                }
            }
        }
        let r = self.expect(&TokenKind::RBracket, "`]`")?;
        Ok(Expr::new(ExprKind::List(items), l.span.merge(r.span)))
    }

    fn parse_dict(&mut self) -> Result<Expr, Diagnostic> {
        let l = self.bump();
        self.skip_newlines();
        let mut entries = Vec::new();
        if !self.at(&TokenKind::RBrace) {
            loop {
                let key = self.parse_expr()?;
                self.skip_newlines();
                self.expect(&TokenKind::Colon, "`:`")?;
                self.skip_newlines();
                let value = self.parse_expr()?;
                entries.push((key, value));
                self.skip_newlines();
                if self.at(&TokenKind::Comma) {
                    self.bump();
                    self.skip_newlines();
                    if self.at(&TokenKind::RBrace) {
                        break;
                    }
                } else {
                    break;
                }
            }
        }
        let r = self.expect(&TokenKind::RBrace, "`}`")?;
        Ok(Expr::new(ExprKind::Dict(entries), l.span.merge(r.span)))
    }

    fn parse_if_expr(&mut self) -> Result<Expr, Diagnostic> {
        let if_tok = self.bump();
        self.skip_newlines();
        let cond = self.parse_expr()?;
        self.skip_newlines();
        let then_block = self.parse_block()?;
        self.skip_newlines();
        self.expect(&TokenKind::Else, "`else`")?;
        self.skip_newlines();
        let else_block = self.parse_block()?;
        let span = if_tok.span.merge(else_block.span);
        Ok(Expr::new(
            ExprKind::If {
                cond: Box::new(cond),
                then_block,
                else_block,
            },
            span,
        ))
    }

    fn parse_paren_group(&mut self) -> Result<Expr, Diagnostic> {
        let l = self.expect(&TokenKind::LParen, "`(`")?;
        let forming = self.forming;
        if forming {
            self.forming = false;
            self.groups.push(Group::forming(l.span));
        }
        let inner = self.parse_expr();
        let r = self.expect(&TokenKind::RParen, "`)`");
        if forming {
            let inner = match inner {
                Ok(inner) => inner,
                Err(e) => {
                    self.groups.pop();
                    return Err(e);
                }
            };
            let r = match r {
                Ok(r) => r,
                Err(e) => {
                    self.groups.pop();
                    return Err(e);
                }
            };
            return self.close_group(inner, l.span.merge(r.span));
        }
        let inner = inner?;
        r?;
        Ok(inner)
    }

    fn lookahead_lambda(&self) -> bool {
        let mut depth = 0usize;
        for (i, tok) in self.toks.iter().enumerate().skip(self.pos) {
            match tok.kind {
                TokenKind::LParen => depth += 1,
                TokenKind::RParen => {
                    depth -= 1;
                    if depth == 0 {
                        let mut j = i + 1;
                        while matches!(self.toks.get(j).map(|t| &t.kind), Some(TokenKind::Newline))
                        {
                            j += 1;
                        }
                        return matches!(self.toks.get(j).map(|t| &t.kind), Some(TokenKind::Arrow));
                    }
                }
                _ => {}
            }
        }
        false
    }

    /// Parses lambda parameters after the opening `(` has been consumed.
    fn parse_lambda_params(&mut self) -> Result<Vec<String>, Diagnostic> {
        self.skip_newlines();
        let mut params = Vec::new();
        if !self.at(&TokenKind::RParen) {
            loop {
                let (name, _) = self.expect_ident()?;
                params.push(name);
                self.skip_newlines();
                if self.at(&TokenKind::Comma) {
                    self.bump();
                    self.skip_newlines();
                } else {
                    break;
                }
            }
        }
        Ok(params)
    }

    fn parse_lambda_body(
        &mut self,
        params: Vec<String>,
        head_span: Span,
    ) -> Result<Expr, Diagnostic> {
        self.expect(&TokenKind::Arrow, "`->`")?;
        self.skip_newlines();
        let saved_forming = std::mem::replace(&mut self.forming, false);
        self.groups.push(Group::barrier(head_span));
        let body = if self.at(&TokenKind::LBrace) {
            self.parse_block().map(FuncBody::Block)
        } else {
            self.parse_expr().map(|e| FuncBody::Expr(Box::new(e)))
        };
        self.groups.pop();
        self.forming = saved_forming;
        let body = body?;
        let end = match &body {
            FuncBody::Block(b) => b.span,
            FuncBody::Expr(e) => e.span,
        };
        Ok(Expr::new(
            ExprKind::Lambda { params, body },
            head_span.merge(end),
        ))
    }

    // -- pipe stages -------------------------------------------------------

    fn parse_pipe_stage(&mut self) -> Result<Expr, Diagnostic> {
        let saved = std::mem::replace(&mut self.forming, true);
        let result = self.parse_pipe_stage_inner();
        self.forming = saved;
        result
    }

    fn parse_pipe_stage_inner(&mut self) -> Result<Expr, Diagnostic> {
        if let TokenKind::Ident(name) = self.peek().kind.clone() {
            let head = self.bump();
            if self.at(&TokenKind::Arrow) {
                return self.parse_lambda_body(vec![name], head.span);
            }
            if self.at(&TokenKind::LParen) {
                let l = self.bump();
                self.groups.push(Group::forming(l.span));
                let saved_forming = std::mem::replace(&mut self.forming, false);
                self.skip_newlines();
                let mut args = Vec::new();
                if !self.at(&TokenKind::RParen) {
                    loop {
                        args.push(self.parse_expr()?);
                        self.skip_newlines();
                        if self.at(&TokenKind::Comma) {
                            self.bump();
                            self.skip_newlines();
                        } else {
                            break;
                        }
                    }
                }
                let r = self.expect(&TokenKind::RParen, "`)`");
                self.forming = saved_forming;
                let r = match r {
                    Ok(r) => r,
                    Err(e) => {
                        self.groups.pop();
                        return Err(e);
                    }
                };
                let mut expr = Expr::new(
                    ExprKind::Call {
                        callee: Box::new(Expr::new(ExprKind::Ident(name), head.span)),
                        args,
                    },
                    head.span.merge(r.span),
                );
                while self.at(&TokenKind::LBracket) {
                    expr = self.parse_index_suffix(expr)?;
                }
                let span = expr.span;
                return self.close_group(expr, head.span.merge(span));
            }
            return Ok(Expr::new(ExprKind::Ident(name), head.span));
        }
        if self.at(&TokenKind::LParen) {
            if self.lookahead_lambda() {
                let l = self.bump();
                let params = self.parse_lambda_params()?;
                let r = self.expect(&TokenKind::RParen, "`)`")?;
                return self.parse_lambda_body(params, l.span.merge(r.span));
            }
            let l = self.bump();
            self.groups.push(Group::forming(l.span));
            let saved_forming = std::mem::replace(&mut self.forming, false);
            let inner = self.parse_expr();
            let r = self.expect(&TokenKind::RParen, "`)`");
            self.forming = saved_forming;
            let inner = match inner {
                Ok(inner) => inner,
                Err(e) => {
                    self.groups.pop();
                    return Err(e);
                }
            };
            let r = match r {
                Ok(r) => r,
                Err(e) => {
                    self.groups.pop();
                    return Err(e);
                }
            };
            return self.close_group(inner, l.span.merge(r.span));
        }
        if let TokenKind::Placeholder(idx) = self.peek().kind {
            let span = self.peek().span;
            let name = if idx == 0 {
                "_".to_string()
            } else {
                format!("_{idx}")
            };
            let suggestion = self.stage_suggestion();
            return Err(self
                .err(
                    codes::PLACEHOLDER,
                    format!("placeholder `{name}` is not inside a function-forming group"),
                    span,
                )
                .with_suggestion(suggestion));
        }
        Err(self.err(
            codes::SYNTAX,
            "expected a pipe stage (identifier, placeholder group or lambda)",
            self.peek().span,
        ))
    }

    fn stage_suggestion(&self) -> String {
        let start = self.peek().span.start;
        let line_end = self.src[start..]
            .find('\n')
            .map(|i| start + i)
            .unwrap_or(self.src.len());
        let text = self.src.get(start..line_end).unwrap_or("").trim();
        if text.is_empty() {
            "wrap the placeholder expression in parentheses".to_string()
        } else {
            format!("wrap the placeholder expression in parentheses: `({text})`")
        }
    }

    // -- placeholder groups ------------------------------------------------

    fn placeholder(&mut self, idx: usize, span: Span) -> Result<Expr, Diagnostic> {
        let inside_group = self.groups.last().map(|g| !g.barrier).unwrap_or(false);
        if !inside_group {
            let name = if idx == 0 {
                "_".to_string()
            } else {
                format!("_{idx}")
            };
            let message = if self.groups.last().is_some_and(|g| g.barrier) {
                format!("placeholder `{name}` cannot cross a lambda or block boundary")
            } else {
                format!("placeholder `{name}` has no enclosing function-forming group")
            };
            return Err(self
                .err(codes::PLACEHOLDER, message, span)
                .with_suggestion("wrap it in parentheses, e.g. `(_ + 1)`"));
        }
        let group = self.groups.last_mut().expect("checked above");
        if idx == 0 {
            group.saw_underscore = true;
        } else {
            group.saw_numbered = true;
            group.max_index = group.max_index.max(idx);
            group.indices.push(idx);
        }
        let name = if idx == 0 {
            "_".to_string()
        } else {
            format!("_{idx}")
        };
        Ok(Expr::new(ExprKind::Ident(name), span))
    }

    fn close_group(&mut self, body: Expr, span: Span) -> Result<Expr, Diagnostic> {
        let group = self.groups.pop().expect("group stack");
        if group.barrier || !group.has_placeholders() {
            return Ok(body);
        }
        if group.saw_underscore && group.saw_numbered {
            return Err(self
                .err(
                    codes::PLACEHOLDER,
                    "cannot mix `_` with `_1`/`_2` placeholders",
                    group.span.merge(span),
                )
                .with_suggestion("use either `_` or numbered placeholders, not both"));
        }
        let params = if group.saw_numbered {
            for index in 1..=group.max_index {
                if !group.indices.contains(&index) {
                    return Err(self
                        .err(
                            codes::PLACEHOLDER,
                            format!("placeholder `_{index}` is missing from the group"),
                            span,
                        )
                        .with_suggestion("numbered placeholders must be contiguous from `_1`"));
                }
            }
            (1..=group.max_index).map(|i| format!("_{i}")).collect()
        } else {
            vec!["_".to_string()]
        };
        Ok(Expr::new(
            ExprKind::Lambda {
                params,
                body: FuncBody::Expr(Box::new(body)),
            },
            span,
        ))
    }
}

fn continuation_after(kind: &TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Plus
            | TokenKind::Minus
            | TokenKind::Star
            | TokenKind::Slash
            | TokenKind::SlashSlash
            | TokenKind::Percent
            | TokenKind::Caret
            | TokenKind::PlusSlash
            | TokenKind::StarSlash
            | TokenKind::Pipe
            | TokenKind::PipeFilter
            | TokenKind::Coalesce
            | TokenKind::DotDot
            | TokenKind::Assign
            | TokenKind::Comma
            | TokenKind::Colon
            | TokenKind::Arrow
            | TokenKind::And
            | TokenKind::Or
            | TokenKind::Not
            | TokenKind::In
            | TokenKind::LParen
            | TokenKind::LBracket
            | TokenKind::LBrace
    )
}

#[cfg(test)]
mod depth_tests {
    use super::Parser;
    use crate::diagnostic::codes;

    fn interpolation(n: usize) -> String {
        let mut source = "1".to_string();
        for _ in 0..n {
            source = format!("\"x{{{source}}}\"");
        }
        source
    }

    fn deep_cases(n: usize) -> Vec<(&'static str, String)> {
        vec![
            ("parens", format!("{}1{}", "(".repeat(n), ")".repeat(n))),
            ("lists", format!("{}1{}", "[".repeat(n), "]".repeat(n))),
            (
                "dicts",
                format!(">{}1{}", "{\"a\":".repeat(n), "}".repeat(n)),
            ),
            ("calls", format!("{}1{}", "f(".repeat(n), ")".repeat(n))),
            ("unary", format!("{}1", "-".repeat(n))),
            ("power", format!("{}2", "2^".repeat(n))),
            ("blocks", format!("{}1{}", "{".repeat(n), "}".repeat(n))),
            ("interpolation", interpolation(n)),
            (
                "else-if",
                format!("if true {{1}} {}else {{2}}", "else if true {1} ".repeat(n)),
            ),
            ("lambda", format!("{}1", "()->".repeat(n))),
            ("iteration", format!("{}1", "i:1..2 ".repeat(n))),
        ]
    }

    #[test]
    fn deep_constructs_are_rejected_structurally() {
        // The documented limits assume at least 8 MiB of stack; the default
        // test thread is smaller, so this mirrors an embedding host.
        let failures = std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(|| {
                let mut failures = Vec::new();
                for (name, source) in deep_cases(200) {
                    match Parser::parse_program(&source) {
                        Err(error)
                            if error.code == codes::SYNTAX && error.message.contains("nesting") => {
                        }
                        Err(error) => failures.push(format!("{name}: unexpected error {error}")),
                        Ok(_) => failures.push(format!("{name}: parsed unexpectedly")),
                    }
                }
                failures
            })
            .unwrap()
            .join()
            .unwrap();
        assert!(failures.is_empty(), "{failures:?}");
    }

    #[test]
    fn moderate_nesting_still_parses() {
        for (name, source) in deep_cases(20) {
            Parser::parse_program(&source).unwrap_or_else(|error| panic!("{name}: {error}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Parser;
    use crate::ast::{BinOp, Expr, ExprKind, FuncBody, StmtKind};
    use crate::diagnostic::codes;

    fn canon(src: &str) -> String {
        Parser::parse_expression(src).unwrap().canonical()
    }

    fn assigned(src: &str) -> Expr {
        let program = Parser::parse_program(src).unwrap();
        match &program.stmts[0].kind {
            StmtKind::Assign { value, .. } => value.clone(),
            other => panic!("expected an assignment, got {other:?}"),
        }
    }

    fn as_lambda(expr: Expr) -> (Vec<String>, Expr) {
        match expr.kind {
            ExprKind::Lambda {
                params,
                body: FuncBody::Expr(body),
            } => (params, *body),
            other => panic!("expected a lambda, got {other:?}"),
        }
    }

    #[test]
    fn s01_s05_arithmetic_after_pipe_keeps_precedence() {
        assert_eq!(canon("a|f*2+1"), "((a|f)*2)+1");
        assert_eq!(canon("a|f/2-1"), "((a|f)/2)-1");
        assert_eq!(canon("a|f-2-1"), "((a|f)-2)-1");
        assert_eq!(canon("a|f+2*3"), "(a|f)+(2*3)");
        assert_eq!(canon("a|f*2+3|g"), "((a|f)*2)+(3|g)");
    }

    #[test]
    fn s06_s07_pipe_binds_tighter_than_arithmetic() {
        // The consolidated canonical table said `(a+b)|f` / `(a*b)|f`,
        // contradicting both the layered grammar and the phase-0 note
        // ("pipe binds tighter than + - * / on the right operand").
        // The table is corrected in the same commit; the grammar wins.
        assert_eq!(canon("a+b|f"), "a+(b|f)");
        assert_eq!(canon("a*b|f"), "a*(b|f)");
        assert_eq!(canon("(a+b)|f"), "(a+b)|f");
        assert_eq!(canon("(a*b)|f"), "(a*b)|f");
    }

    #[test]
    fn s08_s09_range_is_the_pipe_source() {
        assert_eq!(canon("1..10|f"), "(1..10)|f");
        assert_eq!(canon("1..10..2|f"), "(1..10..2)|f");
    }

    #[test]
    fn s10_pipe_applies_to_the_whole_range() {
        let expr = Parser::parse_expression("1+1..10+1|f").unwrap();
        // No constant folding is performed, so bounds stay as written; the
        // shape is what matters: `|f` applies to the range, not to `10+1`.
        assert_eq!(expr.canonical(), "((1+1)..(10+1))|f");
        let ExprKind::Pipe { source, .. } = &expr.kind else {
            panic!("expected a pipe");
        };
        let ExprKind::Range { start, end, .. } = &source.kind else {
            panic!("expected a range source, got {:?}", source.kind);
        };
        assert!(matches!(
            start.kind,
            ExprKind::Binary { op: BinOp::Add, .. }
        ));
        assert!(matches!(end.kind, ExprKind::Binary { op: BinOp::Add, .. }));
    }

    #[test]
    fn placeholders_form_one_lambda() {
        let (params, body) = as_lambda(assigned("x=(_*_)"));
        assert_eq!(params, vec!["_"]);
        assert!(matches!(body.kind, ExprKind::Binary { op: BinOp::Mul, .. }));
    }

    #[test]
    fn primary_placeholder_forms_identity() {
        let (params, body) = as_lambda(assigned("x=(_)"));
        assert_eq!(params, vec!["_"]);
        assert!(matches!(body.kind, ExprKind::Ident(ref name) if name == "_"));
    }

    #[test]
    fn numbered_placeholders_become_distinct_params() {
        let (params, _) = as_lambda(assigned("x=(_1-_2)"));
        assert_eq!(params, vec!["_1", "_2"]);
    }

    #[test]
    fn inner_grouping_parentheses_do_not_form_a_function() {
        let (params, body) = as_lambda(assigned("x=((_+1)*2)"));
        assert_eq!(params, vec!["_"]);
        let ExprKind::Binary {
            op: BinOp::Mul,
            lhs,
            ..
        } = body.kind
        else {
            panic!("expected multiplication");
        };
        assert!(matches!(lhs.kind, ExprKind::Binary { op: BinOp::Add, .. }));
    }

    #[test]
    fn nested_pipe_stage_is_an_independent_group() {
        let expr = assigned("x=a|(_+sum(b|(_*2)))");
        let ExprKind::Pipe { stage, .. } = expr.kind else {
            panic!("expected a pipe");
        };
        let (outer, body) = as_lambda(*stage);
        assert_eq!(outer, vec!["_"]);
        let ExprKind::Binary {
            op: BinOp::Add,
            rhs,
            ..
        } = body.kind
        else {
            panic!("expected addition");
        };
        let ExprKind::Call { args, .. } = rhs.kind else {
            panic!("expected a call");
        };
        let ExprKind::Pipe { stage, .. } = args[0].kind.clone() else {
            panic!("expected an inner pipe");
        };
        let (inner, _) = as_lambda(*stage);
        assert_eq!(inner, vec!["_"]);
    }

    #[test]
    fn mixing_placeholder_styles_is_rejected() {
        let err = Parser::parse_program("x=a|(_+_1)").unwrap_err();
        assert_eq!(err.code, codes::PLACEHOLDER);
        assert!(err.suggestion.is_some());
    }

    #[test]
    fn placeholder_gaps_are_rejected() {
        let err = Parser::parse_program("x=a|(_3)").unwrap_err();
        assert_eq!(err.code, codes::PLACEHOLDER);
    }

    #[test]
    fn placeholders_outside_a_forming_group_are_rejected() {
        for src in [">(_+1)", ">(_+_1)", "a|_*2"] {
            let err = Parser::parse_program(src).unwrap_err();
            assert_eq!(err.code, codes::PLACEHOLDER, "{src}");
            assert!(err.suggestion.is_some(), "{src}");
        }
    }

    #[test]
    fn postfix_index_in_a_pipe_stage_parses() {
        // A02: `stdin|split(_," ")[2]` must parse.
        let expr = Parser::parse_expression("stdin|split(_,\" \")[2]").unwrap();
        let ExprKind::Pipe { stage, .. } = expr.kind else {
            panic!("expected a pipe");
        };
        let (params, body) = as_lambda(*stage);
        assert_eq!(params, vec!["_"]);
        assert!(matches!(body.kind, ExprKind::Index { .. }));
    }

    #[test]
    fn break_and_continue_parse() {
        Parser::parse_program("i:1..3 { if i==2 { continue }; break }").unwrap();
    }

    #[test]
    fn separators_are_required_between_statements() {
        let err = Parser::parse_program("x=1 y=2").unwrap_err();
        assert_eq!(err.code, codes::SYNTAX);
        assert_eq!(err.span.start, 4, "error points at `y`");
        let err = Parser::parse_program(">1 2").unwrap_err();
        assert_eq!(err.code, codes::SYNTAX);
        assert_eq!(err.span.start, 3, "error points at `2`");
    }

    #[test]
    fn oversized_literals_are_rejected_at_parse_time() {
        let err = Parser::parse_expression("9223372036854775808").unwrap_err();
        assert_eq!(err.code, codes::LITERAL);
        // ...unless directly under unary minus (i64::MIN).
        Parser::parse_expression("-9223372036854775808").unwrap();
    }
}
