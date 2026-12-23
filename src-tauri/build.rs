//! Liga ao app o leitor de texto (Tesseract e Leptonica), já compilado por `scripts/tesseract.mjs`.

use std::{env, path::Path};

/// Com UTF-8 declarado, o leitor acha os idiomas mesmo se a pasta da pessoa tiver acento ("C:\Users\João").
const MANIFESTO: &str = r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*" />
    </dependentAssembly>
  </dependency>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <activeCodePage xmlns="http://schemas.microsoft.com/SMI/2019/WindowsSettings">UTF-8</activeCodePage>
    </windowsSettings>
  </application>
</assembly>"#;

fn main() {
    let pasta = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("tesseract");
    assert!(
        pasta.join("versao.txt").exists(),
        "Falta o leitor de texto. Rode antes: node scripts/tesseract.mjs"
    );
    assert!(
        pasta.with_file_name("lupa").join("versao.txt").exists(),
        "Falta o leitor de páginas difíceis. Rode antes: node scripts/lupa.mjs"
    );
    println!("cargo:rerun-if-changed=tesseract/versao.txt");
    println!("cargo:rerun-if-changed=lupa/versao.txt");
    println!("cargo:rustc-link-search=native={}", pasta.display());
    println!("cargo:rustc-link-lib=static=tesseract");
    println!("cargo:rustc-link-lib=static=leptonica");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-lib=c++");
    }
    let windows = tauri_build::WindowsAttributes::new().app_manifest(MANIFESTO);
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows)).unwrap();
}
