fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");

    match embed_resource::compile("assets/app.rc", embed_resource::NONE) {
        embed_resource::CompilationResult::Ok | embed_resource::CompilationResult::NotWindows => {}
        embed_resource::CompilationResult::NotAttempted(reason) => {
            println!("cargo:warning=未嵌入 exe 图标（缺少资源编译器）：{reason}");
        }
        embed_resource::CompilationResult::Failed(reason) => {
            panic!("嵌入 exe 图标失败：{reason}");
        }
    }
}
