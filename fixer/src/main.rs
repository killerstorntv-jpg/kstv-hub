use regex::Regex;
use std::fs;
use std::path::Path;

fn main() -> std::io::Result<()> {
    // 1. Renommer tous les .doc en .rs
    for entry in std::fs::read_dir("..")? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("doc") {
            let new_name = path.with_extension("rs");
            fs::rename(&path, &new_name)?;
            println!("✅ Renommé: {:?}", path.file_name().unwrap());
        }
    }

    // 2. Corriger les fichiers .rs du dossier parent
    for entry in std::fs::read_dir("..")? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("rs") {
            let content = fs::read_to_string(&path)?;
            
            let mut new_content = content
                .replace("Result<(>", "Result<()>")
                .replace("Result<( )>", "Result<()>")
                .replace("Ok(( )", "Ok(())")
                .replace("Ok(()", "Ok(())")
                .replace("0k(()", "Ok(())")
                .replace("“", "\"")
                .replace("”", "\"")
                .replace("’", "'");

            // Supprimer les '1' isolés en début ou fin de ligne (artefacts Word)
            let re_start = Regex::new(r"(?m)^1\s+").unwrap();
            let re_end = Regex::new(r"(?m)\s+1$").unwrap();
            new_content = re_start.replace_all(&new_content, "").to_string();
            new_content = re_end.replace_all(&new_content, "").to_string();

            fs::write(&path, new_content)?;
            println!("✅ Patché: {:?}", path.file_name().unwrap());
        }
    }

    Ok(())
}