use std::{
    fs,
    io::{Cursor, Write},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

use super::*;

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = env::temp_dir().join(format!(
            "oxglt-resource-pack-test-{}-{}-{}",
            std::process::id(),
            label,
            n
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn tiny_png(rgba: [u8; 4]) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(2, 2, image::Rgba(rgba));
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .unwrap();
    bytes
}

#[test]
fn opens_directory_pack_and_reads_meta_and_textures() {
    let dir = TempDir::new("dir");
    let root = dir.path();
    fs::write(
        root.join("pack.mcmeta"),
        r#"{"pack":{"pack_format":15,"description":"Test Pack","supported_formats":[15,22]}}"#,
    )
    .unwrap();
    fs::create_dir_all(root.join("assets/minecraft/textures/block")).unwrap();
    fs::write(
        root.join("assets/minecraft/textures/block/stone.png"),
        tiny_png([200, 10, 20, 255]),
    )
    .unwrap();
    // Legacy pre-1.13 path should also be found.
    fs::create_dir_all(root.join("assets/minecraft/textures/blocks")).unwrap();
    fs::write(
        root.join("assets/minecraft/textures/blocks/oak_planks.png"),
        tiny_png([10, 200, 20, 255]),
    )
    .unwrap();

    let pack = ResourcePack::open(root).unwrap();
    assert_eq!(pack.name, root.file_name().unwrap().to_string_lossy());
    assert_eq!(pack.description, "Test Pack");
    assert_eq!(pack.pack_format, Some(15));
    assert_eq!(pack.supported_formats.as_deref(), Some("15..=22"));
    assert!(!pack.is_jar);

    let stone = pack.read_texture("minecraft:block/stone").unwrap().unwrap();
    assert_eq!((stone.width, stone.height), (2, 2));
    assert_eq!(stone.pixel(0, 0), [200, 10, 20, 255]);
    assert!(
        pack.read_texture("minecraft:block/stone")
            .unwrap()
            .is_some()
    );

    let planks = pack
        .read_texture("minecraft:block/oak_planks")
        .unwrap()
        .unwrap();
    assert_eq!(planks.pixel(1, 1), [10, 200, 20, 255]);
    assert!(
        pack.read_texture("minecraft:block/missing")
            .unwrap()
            .is_none()
    );
}

#[test]
fn opens_zip_pack_with_nested_root_folder() {
    let dir = TempDir::new("zip");
    let zip_path = dir.path().join("nested_pack.zip");
    let meta = r#"{"pack":{"pack_format":18,"description":{"text":"Colored ","extra":[{"text":"Pack"}]}}}"#;
    {
        let file = fs::File::create(&zip_path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        writer.start_file("MyPack/pack.mcmeta", options).unwrap();
        writer.write_all(meta.as_bytes()).unwrap();
        writer
            .start_file("MyPack/assets/minecraft/textures/block/stone.png", options)
            .unwrap();
        writer.write_all(&tiny_png([1, 2, 3, 255])).unwrap();
        writer
            .start_file(
                "MyPack/assets/minecraft/textures/block/Smooth_Stone.PNG",
                options,
            )
            .unwrap();
        writer.write_all(&tiny_png([9, 8, 7, 255])).unwrap();
        writer.finish().unwrap();
    }

    let pack = ResourcePack::open(&zip_path).unwrap();
    assert_eq!(pack.name, "nested_pack");
    assert_eq!(pack.description, "Colored Pack");
    assert_eq!(pack.pack_format, Some(18));
    let stone = pack.read_texture("minecraft:block/stone").unwrap().unwrap();
    assert_eq!(stone.pixel(0, 0), [1, 2, 3, 255]);
    // Case-insensitive zip entry lookup.
    let smooth = pack
        .read_texture("minecraft:block/smooth_stone")
        .unwrap()
        .unwrap();
    assert_eq!(smooth.pixel(0, 0), [9, 8, 7, 255]);
}

#[test]
fn ignores_assets_tree_pack_mcmeta_when_finding_zip_root() {
    let dir = TempDir::new("assets-zip");
    let zip_path = dir.path().join("assets.zip");
    {
        let file = fs::File::create(&zip_path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        // Mimics Mojang's generated assets zip: a top-level folder, no root
        // pack.mcmeta, and metadata files under assets/ and datapacks/.
        writer
            .start_file("minecraft-assets-26.4/assets/pack.mcmeta", options)
            .unwrap();
        writer.write_all(br#"{"language":{}}"#).unwrap();
        writer
            .start_file(
                "minecraft-assets-26.4/data/minecraft/datapacks/test/pack.mcmeta",
                options,
            )
            .unwrap();
        writer.write_all(br#"{"pack":{"pack_format":1}}"#).unwrap();
        writer
            .start_file(
                "minecraft-assets-26.4/assets/minecraft/textures/block/stone.png",
                options,
            )
            .unwrap();
        writer.write_all(&tiny_png([42, 43, 44, 255])).unwrap();
        writer.finish().unwrap();
    }
    let pack = ResourcePack::open(&zip_path).unwrap();
    let stone = pack.read_texture("minecraft:block/stone").unwrap().unwrap();
    assert_eq!(stone.pixel(0, 0), [42, 43, 44, 255]);
}

#[test]
fn opens_assets_only_jar_without_pack_mcmeta() {
    let dir = TempDir::new("jar");
    let jar_path = dir.path().join("1.20.4.jar");
    {
        let file = fs::File::create(&jar_path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        writer
            .start_file(
                "assets/minecraft/textures/block/redstone_torch.png",
                options,
            )
            .unwrap();
        writer.write_all(&tiny_png([250, 60, 30, 255])).unwrap();
        writer.finish().unwrap();
    }
    let pack = ResourcePack::open(&jar_path).unwrap();
    assert!(pack.is_jar);
    assert_eq!(pack.pack_format, None);
    let tex = pack
        .read_texture("minecraft:block/redstone_torch")
        .unwrap()
        .unwrap();
    assert_eq!(tex.width, 2);
}

#[test]
fn finds_nested_pack_folder_when_given_its_parent() {
    let dir = TempDir::new("nested-dir");
    let inner = dir.path().join("My Resource Pack");
    fs::create_dir_all(inner.join("assets/minecraft")).unwrap();
    fs::write(
        inner.join("pack.mcmeta"),
        r#"{"pack":{"pack_format":7,"description":"Nested"}}"#,
    )
    .unwrap();
    let pack = ResourcePack::open(dir.path()).unwrap();
    assert_eq!(pack.name, "My Resource Pack");
    assert_eq!(pack.pack_format, Some(7));
}

#[test]
fn rejects_non_pack_directories_and_files() {
    let dir = TempDir::new("bad");
    fs::write(dir.path().join("random.txt"), "not a pack").unwrap();
    assert!(ResourcePack::open(dir.path()).is_err());
    let random_zip = dir.path().join("not_a_pack.zip");
    {
        let file = fs::File::create(&random_zip).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        writer
            .start_file("hello.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"hi").unwrap();
        writer.finish().unwrap();
    }
    assert!(ResourcePack::open(&random_zip).is_err());
    assert!(ResourcePack::open(&dir.path().join("missing")).is_err());
}
