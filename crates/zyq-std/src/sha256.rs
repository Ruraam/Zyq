//! SHA-256: pure, deterministic UTF-8 string digest.
//!
//! FIPS 180-4. No external dependencies.

use std::io::Read;
use zyq_core::interp::{runtime_error, type_error, Engine};
use zyq_core::{codes, Diagnostic, Span, Value};

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

const INITIAL: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

fn compress(state: &mut [u32; 8], block: &[u8]) {
    let mut w = [0u32; 64];
    for (i, chunk) in block.as_chunks::<4>().0.iter().take(16).enumerate() {
        w[i] = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
    }
    for i in 16..64 {
        let x = w[i - 15];
        let y = w[i - 2];
        let s0 = x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3);
        let s1 = y.rotate_right(17) ^ y.rotate_right(19) ^ (y >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let choice = (e & f) ^ ((!e) & g);
        let t1 = h
            .wrapping_add(s1)
            .wrapping_add(choice)
            .wrapping_add(K[i])
            .wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let majority = (a & b) ^ (a & c) ^ (b & c);
        let t2 = s0.wrapping_add(majority);
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }
    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
    state[4] = state[4].wrapping_add(e);
    state[5] = state[5].wrapping_add(f);
    state[6] = state[6].wrapping_add(g);
    state[7] = state[7].wrapping_add(h);
}

pub(crate) fn digest<F, E>(text: &str, mut checkpoint: F) -> Result<[u8; 32], E>
where
    F: FnMut() -> Result<(), E>,
{
    let bytes = text.as_bytes();
    let mut state = INITIAL;
    let (blocks, remainder) = bytes.as_chunks::<64>();
    for block in blocks {
        checkpoint()?;
        compress(&mut state, block);
    }
    let mut tail = [0u8; 128];
    tail[..remainder.len()].copy_from_slice(remainder);
    tail[remainder.len()] = 0x80;
    let padded_len = if remainder.len() < 56 { 64 } else { 128 };
    let bit_len = (bytes.len() as u64).wrapping_mul(8);
    tail[padded_len - 8..padded_len].copy_from_slice(&bit_len.to_be_bytes());
    for block in tail[..padded_len].as_chunks::<64>().0 {
        checkpoint()?;
        compress(&mut state, block);
    }
    let mut output = [0u8; 32];
    for (chunk, word) in output.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        chunk.copy_from_slice(&word.to_be_bytes());
    }
    Ok(output)
}

fn sha256(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let text = match &args[0] {
        Value::Str(value) => value.text.as_str(),
        other => return Err(type_error(span, "a string", other.type_name())),
    };
    let digest = digest(text, || engine.checkpoint(span))?;
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(64);
    for byte in digest {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    engine.make_str_checked(output, span)
}

pub(crate) fn digest_reader<R, F>(
    reader: &mut R,
    path: &str,
    mut checkpoint: F,
    span: Span,
) -> Result<[u8; 32], Diagnostic>
where
    R: Read,
    F: FnMut() -> Result<(), Diagnostic>,
{
    let mut state = INITIAL;
    let mut input = [0u8; 8192];
    let mut block = [0u8; 64];
    let mut filled = 0usize;
    let mut total_bytes = 0u64;
    loop {
        checkpoint()?;
        let count = reader.read(&mut input).map_err(|error| {
            runtime_error(codes::IO, format!("cannot read `{path}`: {error}"), span).recoverable()
        })?;
        if count == 0 {
            break;
        }
        total_bytes = total_bytes.checked_add(count as u64).ok_or_else(|| {
            runtime_error(
                codes::OVERFLOW,
                "file size exceeds SHA-256 length limit",
                span,
            )
        })?;
        let mut offset = 0usize;
        if filled > 0 {
            let copied = (64 - filled).min(count);
            block[filled..filled + copied].copy_from_slice(&input[..copied]);
            filled += copied;
            offset += copied;
            if filled == 64 {
                checkpoint()?;
                compress(&mut state, &block);
                filled = 0;
            }
        }
        while offset + 64 <= count {
            checkpoint()?;
            compress(&mut state, &input[offset..offset + 64]);
            offset += 64;
        }
        if offset < count {
            filled = count - offset;
            block[..filled].copy_from_slice(&input[offset..count]);
        }
    }
    let bit_len = total_bytes.checked_mul(8).ok_or_else(|| {
        runtime_error(
            codes::OVERFLOW,
            "file size exceeds SHA-256 bit length limit",
            span,
        )
    })?;
    let mut tail = [0u8; 128];
    tail[..filled].copy_from_slice(&block[..filled]);
    tail[filled] = 0x80;
    let padded_len = if filled < 56 { 64 } else { 128 };
    tail[padded_len - 8..padded_len].copy_from_slice(&bit_len.to_be_bytes());
    for final_block in tail[..padded_len].as_chunks::<64>().0 {
        checkpoint()?;
        compress(&mut state, final_block);
    }
    let mut output = [0u8; 32];
    for (chunk, word) in output.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        chunk.copy_from_slice(&word.to_be_bytes());
    }
    Ok(output)
}

pub fn digest_reader_hex<R: Read>(reader: &mut R, path: &str) -> Result<String, Diagnostic> {
    let digest = digest_reader(reader, path, || Ok(()), Span::default())?;
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(64);
    for byte in digest {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    Ok(output)
}

fn sha256_file(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let path = match &args[0] {
        Value::Str(value) => value.text.as_str(),
        other => return Err(type_error(span, "a string path", other.type_name())),
    };
    let mut reader = engine.host_open_file(path, span)?;
    let digest = digest_reader(&mut reader, path, || engine.checkpoint(span), span)?;
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(64);
    for byte in digest {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    engine.make_str_checked(output, span)
}

pub(crate) fn install(engine: &mut Engine) {
    engine.register_native("sha256", 1, Some(1), sha256);
    engine.register_native("sha256_file", 1, Some(1), sha256_file);
}

#[cfg(test)]
mod tests {
    use super::digest;
    fn hash(text: &str) -> String {
        let bytes = digest(text, || Ok::<(), ()>(())).expect("test checkpoint");
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut output = String::with_capacity(64);
        for byte in bytes {
            output.push(HEX[(byte >> 4) as usize] as char);
            output.push(HEX[(byte & 0x0f) as usize] as char);
        }
        output
    }
    #[test]
    fn nist_empty_string() {
        assert_eq!(
            hash(""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }
    #[test]
    fn nist_abc() {
        assert_eq!(
            hash("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
    #[test]
    fn nist_448_bit_message() {
        assert_eq!(
            hash("abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }
    #[test]
    fn nist_896_bit_message() {
        assert_eq!(hash("abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu"), "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1");
    }
    #[test]
    fn nist_one_million_a() {
        assert_eq!(
            hash(&"a".repeat(1_000_000)),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    #[test]
    fn file_stream_nist_one_million_a() {
        let data = vec![b'a'; 1_000_000];
        let mut reader = std::io::Cursor::new(data);
        let digest = super::digest_reader(
            &mut reader,
            "nist-million-a",
            || Ok(()),
            zyq_core::Span::default(),
        )
        .unwrap();
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut output = String::with_capacity(64);
        for byte in digest {
            output.push(HEX[(byte >> 4) as usize] as char);
            output.push(HEX[(byte & 0x0f) as usize] as char);
        }
        assert_eq!(
            output,
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }
    #[test]
    fn file_stream_read_error_is_structured() {
        struct BrokenReader;
        impl std::io::Read for BrokenReader {
            fn read(&mut self, _buffer: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "test unreadable",
                ))
            }
        }
        let error = super::digest_reader(
            &mut BrokenReader,
            "unreadable",
            || Ok(()),
            zyq_core::Span::default(),
        )
        .unwrap_err();
        assert_eq!(error.code, zyq_core::codes::IO);
        assert!(error.recoverable);
    }
}
