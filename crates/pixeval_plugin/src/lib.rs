uniffi::setup_scaffolding!();

// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

pub mod archive;
pub mod binary;
pub mod engine;
pub mod error;
pub mod installer;
pub mod models;

pub use archive::*;
pub use binary::*;
pub use engine::*;
pub use error::*;
pub use installer::*;
pub use models::*;

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn test_plugin_metadata_serde() {
        let meta = PluginMetadata {
            id: "test-plugin".to_string(),
            name: "Test Plugin".to_string(),
            author: "Tester".to_string(),
            version: "1.0.0".to_string(),
            description: "A test plugin".to_string(),
            sdk_version: "5.0.0".to_string(),
            library_path: "".to_string(),
            extensions: vec![PluginExtensionDescriptor {
                kind: "image_transformer".to_string(),
                label: "Grayscale".to_string(),
                description: "Converts images to grayscale".to_string(),
                identifier: "test.grayscale".to_string(),
            }],
            is_active: true,
        };

        let json = serde_json::to_string(&meta).unwrap();
        let deserialized: PluginMetadata = serde_json::from_str(&json).unwrap();
        assert_eq!(meta, deserialized);
    }

    #[test]
    fn test_plugin_engine_lifecycle_and_registration() {
        let engine = PluginHost::new("5.0.0".to_string());
        assert_eq!(engine.current_sdk_version(), "5.0.0");

        let meta = PluginMetadata {
            id: "plugin-1".to_string(),
            name: "My Plugin".to_string(),
            author: "Author".to_string(),
            version: "1.0.0".to_string(),
            description: "Test".to_string(),
            sdk_version: "5.0.0".to_string(),
            library_path: "/path/to/lib".to_string(),
            extensions: vec![],
            is_active: true,
        };

        engine.register_metadata(meta.clone());
        assert_eq!(engine.get_loaded_plugins().len(), 1);
        assert_eq!(engine.get_plugin("plugin-1".to_string()).unwrap().name, "My Plugin");

        assert!(engine.set_plugin_active("plugin-1".to_string(), false).unwrap());
        assert!(!engine.get_plugin("plugin-1".to_string()).unwrap().is_active);

        assert!(engine.unload_plugin("plugin-1".to_string()).unwrap());
        assert_eq!(engine.get_loaded_plugins().len(), 0);
        assert!(engine.unload_plugin("plugin-1".to_string()).is_err());
    }

    #[test]
    fn test_plugin_enumeration() {
        let repo_tmp = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.join("target").join("tmp"))
            .unwrap_or_else(std::env::temp_dir);
        let _ = std::fs::create_dir_all(&repo_tmp);
        let dir = tempfile::Builder::new()
            .prefix("test_plugin_")
            .tempdir_in(&repo_tmp)
            .unwrap_or_else(|_| {
                tempfile::Builder::new()
                    .prefix("test_plugin_")
                    .tempdir()
                    .unwrap()
            });
        let sub = dir.path().join("sub");
        fs::create_dir(&sub).unwrap();

        let ext = if cfg!(target_os = "windows") {
            "dll"
        } else if cfg!(target_os = "macos") {
            "dylib"
        } else {
            "so"
        };

        fs::write(dir.path().join(format!("plugin1.{ext}")), b"dummy").unwrap();
        fs::write(sub.join(format!("plugin2.{ext}")), b"dummy").unwrap();
        fs::write(dir.path().join("ignore.txt"), b"dummy").unwrap();

        let engine = PluginHost::new("5.0.0".to_string());
        let discovered = engine.enumerate_plugins(dir.path().to_string_lossy().to_string());
        assert_eq!(discovered.len(), 2);
    }

    #[test]
    fn test_plugin_enumeration_depth_limit() {
        let repo_tmp = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.join("target").join("tmp"))
            .unwrap_or_else(std::env::temp_dir);
        let _ = std::fs::create_dir_all(&repo_tmp);
        let dir = tempfile::Builder::new()
            .prefix("test_plugin_depth_")
            .tempdir_in(&repo_tmp)
            .unwrap_or_else(|_| {
                tempfile::Builder::new()
                    .prefix("test_plugin_depth_")
                    .tempdir()
                    .unwrap()
            });

        let ext = if cfg!(target_os = "windows") {
            "dll"
        } else if cfg!(target_os = "macos") {
            "dylib"
        } else {
            "so"
        };

        // Create 7 levels of nesting: d0/d1/d2/d3/d4/d5/d6
        let mut curr = dir.path().to_path_buf();
        for i in 1..=7 {
            curr = curr.join(format!("d{i}"));
            fs::create_dir(&curr).unwrap();
            // Put a plugin at depth i
            fs::write(curr.join(format!("plugin_d{i}.{ext}")), b"dummy").unwrap();
        }

        let engine = PluginHost::new("5.0.0".to_string());
        let discovered = engine.enumerate_plugins(dir.path().to_string_lossy().to_string());
        // base = 0:
        // d1 (depth 1) -> plugin_d1 found
        // d2 (depth 2) -> plugin_d2 found
        // d3 (depth 3) -> plugin_d3 found
        // d4 (depth 4) -> plugin_d4 found
        // d5 (depth 5) -> plugin_d5 found
        // d6 (depth 6) -> not entered because depth < 5 check prevents pushing d6 when depth=5
        // So plugins at d1, d2, d3, d4, d5 are found (5 plugins)
        assert_eq!(discovered.len(), 5);
    }

    #[test]
    fn test_binary_inspect_false_positive_prevention() {
        // Text file containing entry point name should NOT be detected as valid binary export
        let dummy_text = b"This is a text file that mentions GetExtensionsHost and pixeval_plugin_metadata in text!";
        assert!(!crate::binary::has_extension_entry_point(dummy_text));
        assert!(crate::binary::inspect_binary_exports(dummy_text).is_err());
    }

    #[test]
    fn test_zip_entry_path_validation_and_zipslip() {
        assert!(crate::archive::validate_zip_entry_path("plugin/my_ext.dll").is_ok());
        assert!(crate::archive::validate_zip_entry_path("sub\\dir\\my_ext.dll").is_ok());

        // Malicious paths
        assert!(crate::archive::validate_zip_entry_path("../evil.dll").is_err());
        assert!(crate::archive::validate_zip_entry_path("../../etc/passwd").is_err());
        assert!(crate::archive::validate_zip_entry_path("plugin/../../evil.dll").is_err());
        assert!(crate::archive::validate_zip_entry_path("C:/Windows/evil.dll").is_err());
        assert!(crate::archive::validate_zip_entry_path("").is_err());
    }

    #[test]
    fn test_zip_single_top_level_directory_detection() {
        use std::io::{Cursor, Write};
        use zip::write::SimpleFileOptions;
        use zip::ZipWriter;

        // Case 1: single root folder
        let mut buf = Cursor::new(Vec::new());
        {
            let mut writer = ZipWriter::new(&mut buf);
            let opts = SimpleFileOptions::default();
            writer.start_file("MyPlugin/lib.dll", opts).unwrap();
            writer.write_all(b"dummy").unwrap();
            writer.start_file("MyPlugin/readme.txt", opts).unwrap();
            writer.write_all(b"readme").unwrap();
            writer.finish().unwrap();
        }
        buf.set_position(0);
        let mut archive = zip::ZipArchive::new(buf).unwrap();
        assert!(crate::archive::contains_single_top_level_directory(&mut archive).unwrap());

        // Case 2: flat root files
        let mut buf2 = Cursor::new(Vec::new());
        {
            let mut writer = ZipWriter::new(&mut buf2);
            let opts = SimpleFileOptions::default();
            writer.start_file("lib.dll", opts).unwrap();
            writer.write_all(b"dummy").unwrap();
            writer.start_file("readme.txt", opts).unwrap();
            writer.write_all(b"readme").unwrap();
            writer.finish().unwrap();
        }
        buf2.set_position(0);
        let mut archive2 = zip::ZipArchive::new(buf2).unwrap();
        assert!(!crate::archive::contains_single_top_level_directory(&mut archive2).unwrap());

        // Case 3: multiple roots
        let mut buf3 = Cursor::new(Vec::new());
        {
            let mut writer = ZipWriter::new(&mut buf3);
            let opts = SimpleFileOptions::default();
            writer.start_file("FolderA/lib.dll", opts).unwrap();
            writer.write_all(b"dummy").unwrap();
            writer.start_file("FolderB/readme.txt", opts).unwrap();
            writer.write_all(b"readme").unwrap();
            writer.finish().unwrap();
        }
        buf3.set_position(0);
        let mut archive3 = zip::ZipArchive::new(buf3).unwrap();
        assert!(!crate::archive::contains_single_top_level_directory(&mut archive3).unwrap());
    }

    #[test]
    fn test_uninstall_target_resolution_and_cleanup() {
        let repo_tmp = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.join("target").join("tmp"))
            .unwrap_or_else(std::env::temp_dir);
        let _ = std::fs::create_dir_all(&repo_tmp);
        let temp_dir = tempfile::Builder::new()
            .prefix("test_uninstall_")
            .tempdir_in(&repo_tmp)
            .unwrap_or_else(|_| {
                tempfile::Builder::new()
                    .prefix("test_uninstall_")
                    .tempdir()
                    .unwrap()
            });
        let ext_dir = temp_dir.path().join("extensions");
        fs::create_dir_all(&ext_dir).unwrap();

        // 1. Direct child file
        let direct_file = ext_dir.join("single.dll");
        fs::write(&direct_file, b"test").unwrap();
        let target1 = crate::installer::get_uninstall_target_relative_path(
            &direct_file.to_string_lossy(),
            &ext_dir.to_string_lossy(),
        );
        assert_eq!(target1.as_deref(), Some("single.dll"));

        // 2. Subdirectory plugin
        let sub_plugin_dir = ext_dir.join("MyPlugin").join("nested");
        fs::create_dir_all(&sub_plugin_dir).unwrap();
        let nested_file = sub_plugin_dir.join("plugin.dll");
        fs::write(&nested_file, b"test").unwrap();
        let target2 = crate::installer::get_uninstall_target_relative_path(
            &nested_file.to_string_lossy(),
            &ext_dir.to_string_lossy(),
        );
        assert_eq!(target2.as_deref(), Some("MyPlugin"));

        // 3. Clean pending uninstalls
        let failed = crate::installer::clean_pending_uninstalls(
            &["single.dll".to_string(), "MyPlugin".to_string(), "nonexistent".to_string()],
            &ext_dir.to_string_lossy(),
        );
        assert!(failed.is_empty());
        assert!(!direct_file.exists());
        assert!(!ext_dir.join("MyPlugin").exists());
    }

    fn create_test_tempdir(prefix: &str) -> tempfile::TempDir {
        let repo_tmp = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.join("target").join("tmp"))
            .unwrap_or_else(std::env::temp_dir);
        let _ = std::fs::create_dir_all(&repo_tmp);
        tempfile::Builder::new()
            .prefix(prefix)
            .tempdir_in(&repo_tmp)
            .unwrap_or_else(|_| tempfile::Builder::new().prefix(prefix).tempdir().unwrap())
    }

    fn create_synthetic_pe32_host_stub(label: &str) -> Vec<u8> {
        let mut pe = vec![0u8; 1024];
        pe[0] = b'M';
        pe[1] = b'Z';
        pe[0x3C..0x40].copy_from_slice(&0x40u32.to_le_bytes());

        pe[0x40..0x44].copy_from_slice(b"PE\0\0");
        pe[0x44..0x46].copy_from_slice(&0x014Cu16.to_le_bytes());
        pe[0x46..0x48].copy_from_slice(&1u16.to_le_bytes());
        pe[0x54..0x56].copy_from_slice(&0xE0u16.to_le_bytes());
        pe[0x56..0x58].copy_from_slice(&0x2000u16.to_le_bytes());

        pe[0x58..0x5A].copy_from_slice(&0x010Bu16.to_le_bytes());
        pe[0x78..0x7C].copy_from_slice(&0x1000u32.to_le_bytes());
        pe[0x7C..0x80].copy_from_slice(&0x0200u32.to_le_bytes());
        pe[0x90..0x94].copy_from_slice(&0x2000u32.to_le_bytes());
        pe[0x94..0x98].copy_from_slice(&0x0200u32.to_le_bytes());
        pe[0xB4..0xB8].copy_from_slice(&16u32.to_le_bytes());
        pe[0xB8..0xBC].copy_from_slice(&0x1000u32.to_le_bytes());
        pe[0xBC..0xC0].copy_from_slice(&0x0100u32.to_le_bytes());

        pe[0x138..0x140].copy_from_slice(b".edata\0\0");
        pe[0x140..0x144].copy_from_slice(&0x0100u32.to_le_bytes());
        pe[0x144..0x148].copy_from_slice(&0x1000u32.to_le_bytes());
        pe[0x148..0x14C].copy_from_slice(&0x0200u32.to_le_bytes());
        pe[0x14C..0x150].copy_from_slice(&0x0200u32.to_le_bytes());
        pe[0x15C..0x160].copy_from_slice(&0x40000040u32.to_le_bytes());

        pe[0x210..0x214].copy_from_slice(&1u32.to_le_bytes());
        pe[0x214..0x218].copy_from_slice(&1u32.to_le_bytes());
        pe[0x218..0x21C].copy_from_slice(&1u32.to_le_bytes());
        pe[0x21C..0x220].copy_from_slice(&0x1028u32.to_le_bytes());
        pe[0x220..0x224].copy_from_slice(&0x102Cu32.to_le_bytes());
        pe[0x224..0x228].copy_from_slice(&0x1030u32.to_le_bytes());
        pe[0x228..0x22C].copy_from_slice(&0x1100u32.to_le_bytes());
        pe[0x22C..0x230].copy_from_slice(&0x1034u32.to_le_bytes());
        pe[0x230..0x232].copy_from_slice(&0u16.to_le_bytes());
        let export_name = b"GetExtensionsHost\0";
        pe[0x234..0x234 + export_name.len()].copy_from_slice(export_name);
        let label_bytes = label.as_bytes();
        let copy_len = label_bytes.len().min(pe.len() - 0x260);
        pe[0x260..0x260 + copy_len].copy_from_slice(&label_bytes[..copy_len]);
        pe
    }

    #[test]
    fn test_zip_duplicate_target_returns_already_exists_and_preserves_sentinels() {
        use std::io::Write;
        use zip::write::SimpleFileOptions;
        use zip::ZipWriter;

        let temp_dir = create_test_tempdir("test_zip_dup_");
        let ext_dir = temp_dir.path().join("extensions");
        fs::create_dir_all(&ext_dir).unwrap();
        let sources_dir = temp_dir.path().join("sources");
        fs::create_dir_all(&sources_dir).unwrap();

        let ext = crate::binary::native_library_extension();
        let host_stub = create_synthetic_pe32_host_stub("dup-test");
        assert!(crate::binary::has_extension_entry_point(&host_stub));

        // 1. Single top-level directory archive conflict
        let top_dir = ext_dir.join("dup-top");
        fs::create_dir_all(&top_dir).unwrap();
        let top_sentinel = top_dir.join("existing.txt");
        fs::write(&top_sentinel, b"keep-top").unwrap();
        let top_zip = sources_dir.join("dup-top.zip");
        {
            let file = fs::File::create(&top_zip).unwrap();
            let mut writer = ZipWriter::new(file);
            let opts = SimpleFileOptions::default();
            writer.start_file(format!("dup-top/host.{ext}"), opts).unwrap();
            writer.write_all(&host_stub).unwrap();
            writer.start_file("dup-top/existing.txt", opts).unwrap();
            writer.write_all(b"overwrite-top").unwrap();
            writer.finish().unwrap();
        }
        let err_top = crate::installer::verify_and_install_plugin(
            &top_zip.to_string_lossy(),
            &ext_dir.to_string_lossy(),
        )
        .unwrap_err();
        assert!(matches!(err_top, PluginError::AlreadyExists { .. }));
        assert_eq!(fs::read_to_string(&top_sentinel).unwrap(), "keep-top");
        assert!(!top_dir.join(format!("host.{ext}")).exists());

        // 2. Flat archive conflict (uses archive stem directory)
        let flat_dir = ext_dir.join("dup-flat");
        fs::create_dir_all(&flat_dir).unwrap();
        let flat_sentinel = flat_dir.join("existing.txt");
        fs::write(&flat_sentinel, b"keep-flat").unwrap();
        let flat_zip = sources_dir.join("dup-flat.zip");
        {
            let file = fs::File::create(&flat_zip).unwrap();
            let mut writer = ZipWriter::new(file);
            let opts = SimpleFileOptions::default();
            writer.start_file(format!("host.{ext}"), opts).unwrap();
            writer.write_all(&host_stub).unwrap();
            writer.start_file("existing.txt", opts).unwrap();
            writer.write_all(b"overwrite-flat").unwrap();
            writer.finish().unwrap();
        }
        let err_flat = crate::installer::verify_and_install_plugin(
            &flat_zip.to_string_lossy(),
            &ext_dir.to_string_lossy(),
        )
        .unwrap_err();
        assert!(matches!(err_flat, PluginError::AlreadyExists { .. }));
        assert_eq!(fs::read_to_string(&flat_sentinel).unwrap(), "keep-flat");
        assert!(!flat_dir.join(format!("host.{ext}")).exists());
    }

    #[test]
    fn test_zip_mid_extraction_failure_cleans_up_partial_directory() {
        use std::io::Write;
        use zip::write::SimpleFileOptions;
        use zip::{CompressionMethod, ZipWriter};

        let temp_dir = create_test_tempdir("test_zip_partial_");
        let ext_dir = temp_dir.path().join("extensions");
        fs::create_dir_all(&ext_dir).unwrap();
        let sources_dir = temp_dir.path().join("sources");
        fs::create_dir_all(&sources_dir).unwrap();

        let ext = crate::binary::native_library_extension();
        let host_stub = create_synthetic_pe32_host_stub("partial");
        let marker = b"CORRUPT_PAYLOAD_MARKER_BYTES_0123456789";

        let partial_zip = sources_dir.join("partial.zip");
        let mut raw_zip = Vec::new();
        {
            let cursor = std::io::Cursor::new(&mut raw_zip);
            let mut writer = ZipWriter::new(cursor);
            let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            writer.start_file(format!("partial/host.{ext}"), stored).unwrap();
            writer.write_all(&host_stub).unwrap();
            writer.start_file("partial/payload.bin", stored).unwrap();
            writer.write_all(marker).unwrap();
            writer.finish().unwrap();
        }
        let pos = raw_zip
            .windows(marker.len())
            .position(|w| w == marker)
            .expect("stored marker must exist");
        raw_zip[pos] = b'X';
        fs::write(&partial_zip, &raw_zip).unwrap();

        let err = crate::installer::verify_and_install_plugin(
            &partial_zip.to_string_lossy(),
            &ext_dir.to_string_lossy(),
        )
        .unwrap_err();
        assert!(matches!(err, PluginError::Io { .. }));
        assert!(!ext_dir.join("partial").exists());
    }

    #[test]
    fn test_standalone_library_duplicate_returns_already_exists() {
        let temp_dir = create_test_tempdir("test_standalone_dup_");
        let ext_dir = temp_dir.path().join("extensions");
        fs::create_dir_all(&ext_dir).unwrap();
        let sources_dir = temp_dir.path().join("sources");
        fs::create_dir_all(&sources_dir).unwrap();

        let ext = crate::binary::native_library_extension();
        let dest = ext_dir.join(format!("dup.{ext}"));
        fs::write(&dest, b"original-sentinel").unwrap();
        let src = sources_dir.join(format!("dup.{ext}"));
        fs::write(&src, create_synthetic_pe32_host_stub("dup-standalone")).unwrap();

        let err = crate::installer::verify_and_install_plugin(
            &src.to_string_lossy(),
            &ext_dir.to_string_lossy(),
        )
        .unwrap_err();
        assert!(matches!(err, PluginError::AlreadyExists { .. }));
        assert_eq!(fs::read_to_string(&dest).unwrap(), "original-sentinel");
    }
}

