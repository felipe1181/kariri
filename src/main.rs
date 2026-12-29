use std::path::Path;
use std::process::ExitCode;

const AJUDA: &str = "\
Kariri: linguagem de programação compilada

Uso:
  kariri run <arquivo.kri>    Compila e executa
  kariri build <arquivo.kri>  Gera um binário nativo
  kariri --version            Mostra a versão
  kariri --help               Mostra esta ajuda

Pré-alfa: run e build ainda não foram implementados.";

fn executar(args: &[String]) -> Result<String, String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        [] | ["--help" | "-h"] => Ok(AJUDA.to_string()),
        ["--version" | "-V"] => Ok(format!("kariri {}", env!("CARGO_PKG_VERSION"))),
        [comando @ ("run" | "build"), arquivo] => {
            validar_arquivo(Path::new(arquivo))?;
            Err(format!("`kariri {comando}` ainda não foi implementado"))
        }
        [comando @ ("run" | "build"), ..] => Err(format!("uso: kariri {comando} <arquivo.kri>")),
        [outro, ..] => Err(format!(
            "comando desconhecido: `{outro}`. Veja `kariri --help`"
        )),
    }
}

fn validar_arquivo(caminho: &Path) -> Result<(), String> {
    if caminho.extension().is_none_or(|ext| ext != "kri") {
        return Err(format!("`{}` não tem a extensão .kri", caminho.display()));
    }
    if !caminho.is_file() {
        return Err(format!("arquivo não encontrado: `{}`", caminho.display()));
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match executar(&args) {
        Ok(texto) => {
            println!("{texto}");
            ExitCode::SUCCESS
        }
        Err(erro) => {
            eprintln!("erro: {erro}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rodar(args: &[&str]) -> Result<String, String> {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        executar(&args)
    }

    #[test]
    fn mostra_versao() {
        assert!(rodar(&["--version"]).unwrap().starts_with("kariri "));
    }

    #[test]
    fn recusa_outra_extensao() {
        assert!(rodar(&["run", "ola.txt"]).unwrap_err().contains(".kri"));
    }

    #[test]
    fn avisa_arquivo_inexistente() {
        assert!(rodar(&["build", "nao-existe.kri"])
            .unwrap_err()
            .contains("não encontrado"));
    }

    #[test]
    fn recusa_comando_desconhecido() {
        assert!(rodar(&["dancar"]).unwrap_err().contains("desconhecido"));
    }
}
