fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/x-music.rc");
        println!("cargo:rerun-if-changed=assets/x-music.ico");
        embed_resource::compile(
            "assets/x-music.rc",
            embed_resource::ParamsIncludeDirs(["assets"]),
        )
        .manifest_optional()
        .expect("compile Windows icon resource");
    }
}
