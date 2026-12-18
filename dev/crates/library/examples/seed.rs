//! 開発用: 指定DBにフォルダを登録する。 cargo run -p kp-library --example seed -- <db> <folder>
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let db = kp_library::Db::open(std::path::Path::new(&a[1])).unwrap();
    db.add_folder(std::path::Path::new(&a[2])).unwrap();
}
