# ZYQ — fiche de test S24+ (DebAI-Launcher / Termux)

Binaire : ARM64 musl statique D6 (1 574 152 o, SHA préfixe 510fdafb).
Copier dans Debian, chmod +x, puis :

./zyq -e '>+/(1..100)^2'                    # 338350
./zyq -e '>1..20|?(_%2==0)|(_^2)'           # [4, 16, ...]
./zyq -e '>mean([1,2,3,4])'                 # 2.5
./zyq -e '>to_json({a:[1,2]})'              # {"a":[1,2]}
./zyq -e '>read("/etc/hostname")'            # E_CAPABILITY attendu
./zyq --allow fs.read -e '>len(read("/etc/hostname"))>=0'  # true
printf 'ERROR x\nok\nERROR y\n' | ./zyq --allow stdin -e '>count(stdin|?contains(_,"ERROR"))'  # 2
./zyq --fuel 10 -e '>count(1..1000000)'     # E_FUEL attendu
./zyq --repl                                # 1+1 puis ans

Noter : environnement (PRoot/UML/Termux), sorties exactes,
temps de démarrage ressenti. Renvoyer les sorties à Muse.
