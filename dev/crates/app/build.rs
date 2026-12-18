//! Windows の実行ファイルにアイコンと名前を埋め込む (タスクバー・エクスプローラー・タイトルバー用)。
fn main() {
    println!("cargo:rerun-if-changed=../../assets/icon.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icon.ico");
        res.set("ProductName", "kawaiiplayer2");
        res.set("FileDescription", "kawaiiplayer2");
        if let Err(e) = res.compile() {
            println!("cargo:warning=アイコンを埋め込めませんでした: {e}");
        }
    }
}
