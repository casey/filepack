use super::*;

#[test]
fn create_allows_extra_files_in_web_packages() {
  Test::new()
    .unstable()
    .write(
      "filepack.yaml",
      "
        media:
          type: web
      ",
    )
    .touch("static/index.html")
    .touch("static/bar.txt")
    .create_dir("static/foo")
    .arg("create")
    .success();
}

#[test]
fn create_allows_nested_paths() {
  Test::new()
    .write("foo/bar.md", "baz")
    .write("foo/baz.png", image(2, 1, ImageFormat::Png))
    .write(
      "filepack.yaml",
      "
        readme: foo/bar.md
        media:
          type: image
          items:
            - path: foo/baz.png
      ",
    )
    .arg("create")
    .success()
    .arg("verify")
    .stderr_regex("successfully verified .*")
    .success();
}

#[test]
fn create_checks_audio_discs() {
  #[track_caller]
  fn case(paths: [&str; 3], expected: Option<&str>) {
    let mut test = Test::new();

    for (path, track) in [("foo.flac", "1"), ("bar.flac", "2")] {
      test = test.write(
        path,
        FlacBuilder::new()
          .tag("ALBUM", "qux")
          .tag("ARTIST", "baz")
          .tag("DISCNUMBER", "1")
          .tag("DISCTOTAL", "2")
          .tag("TITLE", "foo")
          .tag("TRACKNUMBER", track)
          .tag("TRACKTOTAL", "2")
          .build(),
      );
    }

    let test = test
      .write(
        "baz.mp3",
        Mp3Builder::new()
          .tag("TALB", "qux")
          .tag("TPE1", "baz")
          .tag("TPOS", "2/2")
          .tag("TIT2", "bar")
          .tag("TRCK", "1/1")
          .frames(1)
          .build(),
      )
      .write(
        "filepack.yaml",
        format!(
          "
            creator: baz
            title: qux
            media:
              type: audio
              items:
                - path: {}
                - path: {}
                - path: {}
          ",
          paths[0], paths[1], paths[2],
        ),
      )
      .arg("create");

    if let Some(expected) = expected {
      test.stderr(expected).failure();
    } else {
      test.success();
    }
  }

  case(["foo.flac", "bar.flac", "baz.mp3"], None);
  case(
    ["foo.flac", "baz.mp3", "bar.flac"],
    Some(
      "
        error: invalid track position
               └─ track `baz.mp3` is disc 2 track 1 but expected disc 1 track 2
      ",
    ),
  );
}

#[test]
fn create_checks_metadata() {
  Test::new()
    .write(
      "filepack.yaml",
      "
        title: Foo
        readme: README.md
      ",
    )
    .arg("create")
    .stderr("error: file referenced in metadata missing: `README.md`\n")
    .failure();
}

#[test]
fn create_does_not_write_metadata_deco_on_failure() {
  Test::new()
    .unstable()
    .write(
      "filepack.yaml",
      "
        media:
          type: web
      ",
    )
    .touch("static/index.html")
    .touch("bar.txt")
    .arg("create")
    .stderr(
      "
        error: found 1 extra file not referenced in metadata
               └─ `bar.txt`
      ",
    )
    .failure()
    .unstable()
    .remove_file("bar.txt")
    .arg("create")
    .success();
}

#[test]
fn create_extracts_artwork_dimensions() {
  Test::new()
    .write("cover.png", image(2, 2, ImageFormat::Png))
    .write("filepack.yaml", "artwork: cover.png")
    .arg("create")
    .success()
    .arg("metadata")
    .stdout(
      r#"
        {
          "artwork": {
            "alpha": false,
            "bit_depth": 8,
            "color_type": "rgb",
            "dimensions": {
              "height": 2,
              "width": 2
            },
            "format": "png",
            "orientation": {
              "mirrored": false,
              "rotation": 0
            },
            "path": "cover.png"
          }
        }
      "#,
    )
    .success();
}

#[test]
fn create_extracts_document_items() {
  Test::new()
    .write("foo.pdf", PdfBuilder::new().pages(2).title("bar").build())
    .write(
      "filepack.yaml",
      "
        media:
          type: document
          items:
            - path: foo.pdf
      ",
    )
    .arg("create")
    .success()
    .arg("metadata")
    .stdout(
      r#"
        {
          "media": {
            "type": "document",
            "items": [
              {
                "content": {
                  "format": "pdf",
                  "pages": 2,
                  "path": "foo.pdf"
                },
                "title": "bar"
              }
            ]
          }
        }
      "#,
    )
    .success();
}

#[test]
fn create_extracts_image_dimensions() {
  Test::new()
    .write("foo.png", image(2, 1, ImageFormat::Png))
    .write(
      "filepack.yaml",
      "
        media:
          type: image
          items:
            - path: foo.png
      ",
    )
    .arg("create")
    .success()
    .arg("metadata")
    .stdout(
      r#"
        {
          "media": {
            "type": "image",
            "items": [
              {
                "content": {
                  "alpha": false,
                  "bit_depth": 8,
                  "color_type": "rgb",
                  "dimensions": {
                    "height": 1,
                    "width": 2
                  },
                  "format": "png",
                  "orientation": {
                    "mirrored": false,
                    "rotation": 0
                  },
                  "path": "foo.png"
                }
              }
            ]
          }
        }
      "#,
    )
    .success()
    .arg("verify")
    .stderr_regex("successfully verified .*")
    .success();
}

#[test]
fn create_extracts_image_title() {
  Test::new()
    .write("foo.png", PngBuilder::new().text("Title", "bar").build())
    .write(
      "filepack.yaml",
      "
        media:
          type: image
          items:
            - path: foo.png
      ",
    )
    .arg("create")
    .success()
    .arg("metadata")
    .stdout(
      r#"
        {
          "media": {
            "type": "image",
            "items": [
              {
                "content": {
                  "alpha": false,
                  "bit_depth": 8,
                  "color_type": "rgb",
                  "dimensions": {
                    "height": 1,
                    "width": 1
                  },
                  "format": "png",
                  "orientation": {
                    "mirrored": false,
                    "rotation": 0
                  },
                  "path": "foo.png"
                },
                "title": "bar"
              }
            ]
          }
        }
      "#,
    )
    .success();
}

#[test]
fn create_extracts_m4a_track_tags() {
  Test::new()
    .write(
      "foo.m4a",
      Mp4Builder::new()
        .tag(*b"\xa9alb", "qux")
        .tag(*b"\xa9ART", "baz")
        .tag(*b"\xa9nam", "bar")
        .pair_tag(*b"disk", 1, 1)
        .pair_tag(*b"trkn", 1, 1)
        .frame_count(2)
        .audio_track(0x40)
        .build(),
    )
    .write(
      "filepack.yaml",
      "
        creator: baz
        title: qux
        media:
          type: audio
          items:
            - path: foo.m4a
      ",
    )
    .arg("create")
    .success()
    .arg("metadata")
    .stdout(
      r#"
        {
          "creator": "baz",
          "media": {
            "type": "audio",
            "items": [
              {
                "content": {
                  "channels": 2,
                  "codec": "aac",
                  "format": "mp4",
                  "path": "foo.m4a",
                  "sample_rate": 44100,
                  "samples": 2,
                  "size": 2
                },
                "title": "bar"
              }
            ]
          },
          "title": "qux"
        }
      "#,
    )
    .success()
    .arg("verify")
    .stderr_regex("successfully verified .*")
    .success();
}

#[test]
fn create_extracts_text_items() {
  Test::new()
    .write("foo.md", "bar")
    .write(
      "filepack.yaml",
      "
        media:
          type: text
          items:
            - path: foo.md
              title: baz
      ",
    )
    .arg("create")
    .success()
    .arg("metadata")
    .stdout(
      r#"
        {
          "media": {
            "type": "text",
            "items": [
              {
                "content": {
                  "format": "markdown",
                  "path": "foo.md"
                },
                "title": "baz"
              }
            ]
          }
        }
      "#,
    )
    .success();
}

#[test]
fn create_extracts_track_tags() {
  Test::new()
    .write(
      "foo.flac",
      FlacBuilder::new()
        .tag("ALBUM", "qux")
        .tag("ARTIST", "baz")
        .tag("DISCNUMBER", "1")
        .tag("DISCTOTAL", "1")
        .tag("TITLE", "bar")
        .tag("TRACKNUMBER", "1")
        .tag("TRACKTOTAL", "1")
        .build(),
    )
    .write(
      "filepack.yaml",
      "
        creator: baz
        title: qux
        package:
          creator: foo
          title: bar
        media:
          type: audio
          items:
            - path: foo.flac
      ",
    )
    .arg("create")
    .success()
    .arg("metadata")
    .stdout(
      r#"
        {
          "creator": "baz",
          "media": {
            "type": "audio",
            "items": [
              {
                "content": {
                  "channels": 2,
                  "codec": "flac",
                  "format": "flac",
                  "path": "foo.flac",
                  "sample_bits": 16,
                  "sample_rate": 44100,
                  "samples": 44100,
                  "size": 1024
                },
                "title": "bar"
              }
            ]
          },
          "package": {
            "creator": "foo",
            "title": "bar"
          },
          "title": "qux"
        }
      "#,
    )
    .success()
    .arg("verify")
    .stderr_regex("successfully verified .*")
    .success();
}

#[test]
fn create_extracts_video_metadata() {
  Test::new()
    .write(
      "foo.mp4",
      Mp4Builder::new()
        .duration(1500)
        .frame_count(30)
        .video_track(2, 1)
        .audio_track(0x40)
        .name("bar")
        .build(),
    )
    .write(
      "filepack.yaml",
      "
        media:
          type: video
          items:
            - path: foo.mp4
      ",
    )
    .arg("create")
    .success()
    .arg("metadata")
    .stdout(
      r#"
        {
          "media": {
            "type": "video",
            "items": [
              {
                "content": {
                  "duration": 1500,
                  "format": "mp4",
                  "path": "foo.mp4",
                  "tracks": [
                    {
                      "codec": "h264",
                      "info": {
                        "type": "video",
                        "bit_depth": 8,
                        "chroma_subsampling": "4:2:0",
                        "dimensions": {
                          "height": 1,
                          "width": 2
                        },
                        "frames": 30,
                        "orientation": {
                          "mirrored": false,
                          "rotation": 0
                        }
                      },
                      "size": 30
                    },
                    {
                      "codec": "aac",
                      "info": {
                        "type": "audio",
                        "channels": 2,
                        "sample_rate": 44100
                      },
                      "size": 30
                    }
                  ]
                },
                "title": "bar"
              }
            ]
          }
        }
      "#,
    )
    .success()
    .arg("verify")
    .stderr_regex("successfully verified .*")
    .success();
}

#[test]
fn create_force_overwrites_thumbnails() {
  Test::new()
    .write("foo.jpg", image(1280, 640, ImageFormat::Jpeg))
    .write(
      "filepack.yaml",
      "
        media:
          type: image
          items:
            - path: foo.jpg
      ",
    )
    .write("thumbnails/foo.jpg", "bar")
    .args(["create", "--force"])
    .success()
    .arg("verify")
    .stderr_regex("successfully verified .*")
    .success();
}

#[test]
fn create_generates_thumbnails() {
  Test::new()
    .write("foo.jpg", image(1280, 640, ImageFormat::Jpeg))
    .write("bar/baz.png", image_alpha(1280, 640, 128, ImageFormat::Png))
    .write(
      "filepack.yaml",
      "
        media:
          type: image
          items:
            - path: foo.jpg
            - path: bar/baz.png
      ",
    )
    .args(["create"])
    .success()
    .arg("metadata")
    .stdout(
      r#"
        {
          "media": {
            "type": "image",
            "items": [
              {
                "content": {
                  "alpha": false,
                  "bit_depth": 8,
                  "chroma_subsampling": "4:4:4",
                  "color_type": "rgb",
                  "dimensions": {
                    "height": 640,
                    "width": 1280
                  },
                  "format": "jpeg",
                  "orientation": {
                    "mirrored": false,
                    "rotation": 0
                  },
                  "path": "foo.jpg"
                }
              },
              {
                "content": {
                  "alpha": true,
                  "bit_depth": 8,
                  "color_type": "rgb",
                  "dimensions": {
                    "height": 640,
                    "width": 1280
                  },
                  "format": "png",
                  "orientation": {
                    "mirrored": false,
                    "rotation": 0
                  },
                  "path": "bar/baz.png"
                }
              }
            ]
          },
          "thumbnails": {
            "bar/baz.png": {
              "alpha": true,
              "bit_depth": 8,
              "color_type": "rgb",
              "dimensions": {
                "height": 512,
                "width": 1024
              },
              "format": "png",
              "orientation": {
                "mirrored": false,
                "rotation": 0
              },
              "path": "thumbnails/baz.png"
            },
            "foo.jpg": {
              "alpha": false,
              "bit_depth": 8,
              "chroma_subsampling": "4:4:4",
              "color_type": "rgb",
              "dimensions": {
                "height": 512,
                "width": 1024
              },
              "format": "jpeg",
              "orientation": {
                "mirrored": false,
                "rotation": 0
              },
              "path": "thumbnails/foo.jpg"
            }
          }
        }
      "#,
    )
    .success()
    .arg("verify")
    .stderr_regex("successfully verified .*")
    .success();
}

#[test]
fn create_loads_video_placeholder() {
  Test::new()
    .write("foo.mp4", Mp4Builder::new().video_track(2, 1).build())
    .write("bar.png", image(2, 1, ImageFormat::Png))
    .write(
      "filepack.yaml",
      "
        media:
          type: video
          items:
            - path: foo.mp4
              placeholder: bar.png
      ",
    )
    .arg("create")
    .success()
    .arg("metadata")
    .stdout(
      r#"
        {
          "media": {
            "type": "video",
            "items": [
              {
                "content": {
                  "duration": 0,
                  "format": "mp4",
                  "path": "foo.mp4",
                  "placeholder": {
                    "alpha": false,
                    "bit_depth": 8,
                    "color_type": "rgb",
                    "dimensions": {
                      "height": 1,
                      "width": 2
                    },
                    "format": "png",
                    "orientation": {
                      "mirrored": false,
                      "rotation": 0
                    },
                    "path": "bar.png"
                  },
                  "tracks": [
                    {
                      "codec": "h264",
                      "info": {
                        "type": "video",
                        "bit_depth": 8,
                        "chroma_subsampling": "4:2:0",
                        "dimensions": {
                          "height": 1,
                          "width": 2
                        },
                        "frames": 0,
                        "orientation": {
                          "mirrored": false,
                          "rotation": 0
                        }
                      },
                      "size": 0
                    }
                  ]
                }
              }
            ]
          }
        }
      "#,
    )
    .success()
    .arg("verify")
    .stderr_regex("successfully verified .*")
    .success();
}

#[test]
fn create_no_generate_skips_thumbnails() {
  Test::new()
    .write("foo.jpg", image(1, 1, ImageFormat::Jpeg))
    .write("filepack.yaml", "artwork: foo.jpg")
    .args(["create", "--no-generate"])
    .assert_absent("thumbnails")
    .success();
}

#[test]
fn create_rejects_audio_metadata() {
  #[track_caller]
  fn case(metadata: &str, expected: &str) {
    Test::new()
      .write(
        "foo.flac",
        FlacBuilder::new()
          .tag("ALBUM", "qux")
          .tag("ARTIST", "baz")
          .tag("DISCNUMBER", "1")
          .tag("DISCTOTAL", "1")
          .tag("TITLE", "bar")
          .tag("TRACKNUMBER", "1")
          .tag("TRACKTOTAL", "1")
          .build(),
      )
      .write("cover.png", PngBuilder::new().build())
      .write(
        "filepack.yaml",
        format!(
          "{metadata}\nartwork: cover.png\nmedia:\n  type: audio\n  items:\n    - path: foo.flac\n"
        ),
      )
      .args(["create"])
      .assert_file_count(".", 3)
      .stderr(expected)
      .failure();
  }

  case("title: qux", "error: metadata missing creator\n");
  case("creator: baz", "error: metadata missing title\n");
  case(
    "creator: foo\ntitle: qux",
    "error: track `foo.flac` artist tag `baz` does not match metadata creator `foo`\n",
  );
  case(
    "creator: baz\ntitle: foo",
    "error: track `foo.flac` album tag `qux` does not match metadata title `foo`\n",
  );
  case(
    "creator: BAZ\ntitle: qux",
    "error: track `foo.flac` artist tag `baz` does not match metadata creator `BAZ`\n",
  );
  case(
    "creator: baz\ntitle: QUX",
    "error: track `foo.flac` album tag `qux` does not match metadata title `QUX`\n",
  );
}

#[test]
fn create_rejects_existing_thumbnails() {
  Test::new()
    .write("foo.jpg", image(2, 1, ImageFormat::Jpeg))
    .write(
      "filepack.yaml",
      "
        media:
          type: image
          items:
            - path: foo.jpg
      ",
    )
    .write("thumbnails/foo.jpg", "bar")
    .args(["create"])
    .stderr_path(
      "error: thumbnail for `foo.jpg` conflicts with `thumbnails/foo.jpg`, use `--force` to \
      overwrite it\n",
    )
    .failure();
}

#[test]
fn create_rejects_extra_files_in_media_packages() {
  Test::new()
    .write(
      "foo.flac",
      FlacBuilder::new()
        .tag("ALBUM", "qux")
        .tag("ARTIST", "baz")
        .tag("DISCNUMBER", "1")
        .tag("DISCTOTAL", "1")
        .tag("TITLE", "bar")
        .tag("TRACKNUMBER", "1")
        .tag("TRACKTOTAL", "1")
        .build(),
    )
    .write(
      "filepack.yaml",
      "
        creator: baz
        title: qux
        media:
          type: audio
          items:
            - path: foo.flac
      ",
    )
    .touch("bar.txt")
    .create_dir("empty")
    .arg("create")
    .stderr(
      "
        error: found 2 extra files not referenced in metadata
               ├─ `bar.txt`
               └─ `empty`
      ",
    )
    .failure();
}

#[test]
fn create_rejects_extra_files_in_web_packages() {
  Test::new()
    .unstable()
    .write(
      "filepack.yaml",
      "
        media:
          type: web
      ",
    )
    .touch("static/index.html")
    .touch("bar.txt")
    .arg("create")
    .stderr(
      "
        error: found 1 extra file not referenced in metadata
               └─ `bar.txt`
      ",
    )
    .failure();
}

#[test]
fn create_rejects_flac_missing_track_total() {
  Test::new()
    .write(
      "foo.flac",
      FlacBuilder::new()
        .tag("ALBUM", "qux")
        .tag("ARTIST", "baz")
        .tag("DISCNUMBER", "1")
        .tag("DISCTOTAL", "1")
        .tag("TITLE", "bar")
        .tag("TRACKNUMBER", "1")
        .build(),
    )
    .write(
      "filepack.yaml",
      "
        creator: baz
        title: qux
        media:
          type: audio
          items:
            - path: foo.flac
      ",
    )
    .arg("create")
    .stderr(
      "
        error: invalid audio track `foo.flac`
               └─ missing `TRACKTOTAL` tag
      ",
    )
    .failure();
}

#[test]
fn create_rejects_invalid_documents() {
  Test::new()
    .write("foo.pdf", "bar")
    .write(
      "filepack.yaml",
      "
        media:
          type: document
          items:
            - path: foo.pdf
      ",
    )
    .arg("create")
    .stderr(
      "
        error: invalid document `foo.pdf`
               └─ failed to decode PDF
      ",
    )
    .failure();
}

#[test]
fn create_rejects_invalid_track_positions() {
  Test::new()
    .write(
      "foo.flac",
      FlacBuilder::new()
        .tag("ALBUM", "qux")
        .tag("ARTIST", "baz")
        .tag("DISCNUMBER", "1")
        .tag("DISCTOTAL", "1")
        .tag("TITLE", "bar")
        .tag("TRACKNUMBER", "2")
        .tag("TRACKTOTAL", "2")
        .build(),
    )
    .write(
      "filepack.yaml",
      "
        creator: baz
        title: qux
        media:
          type: audio
          items:
            - path: foo.flac
      ",
    )
    .arg("create")
    .stderr(
      "
        error: invalid track position
               └─ track `foo.flac` is disc 1 track 2 but expected disc 1 track 1
      ",
    )
    .failure();
}

#[test]
fn create_rejects_invalid_tracks() {
  Test::new()
    .write("foo.flac", "barbar")
    .write(
      "filepack.yaml",
      "
        creator: baz
        title: qux
        media:
          type: audio
          items:
            - path: foo.flac
      ",
    )
    .arg("create")
    .stderr_regex(
      "
        error: invalid audio track `foo.flac`
               ├─ failed to decode FLAC
               └─ Ill-formed FLAC stream: .*
      ",
    )
    .failure();
}

#[test]
fn create_rejects_invalid_utf8_text() {
  #[track_caller]
  fn case(path: &str, yaml: &str) {
    Test::new()
      .write(path, vec![0xff])
      .write("filepack.yaml", yaml)
      .arg("create")
      .stderr_regex(&format!(
        "
          error: text file `.*{}` is not valid UTF-8
                 └─ invalid utf-8 sequence of 1 bytes from index 0
        ",
        regex::escape(path),
      ))
      .failure();
  }

  case(
    "COLOPHON.md",
    "
      package:
        colophon: COLOPHON.md
    ",
  );

  case(
    "LICENSE.txt",
    "
      rights:
        status: licensed
        texts:
          - LICENSE.txt
    ",
  );

  case(
    "foo.md",
    "
      media:
        type: text
        items:
          - path: foo.md
            title: bar
    ",
  );

  case(
    "README.md",
    "
      readme: README.md
    ",
  );
}

#[test]
fn create_rejects_invalid_videos() {
  Test::new()
    .write("foo.mp4", "barbar")
    .write(
      "filepack.yaml",
      "
        media:
          type: video
          items:
            - path: foo.mp4
      ",
    )
    .arg("create")
    .stderr(
      "
        error: invalid video `foo.mp4`
               ├─ failed to decode MP4
               └─ truncated
      ",
    )
    .failure();
}

#[test]
fn create_rejects_m4a_missing_disc_total() {
  Test::new()
    .write(
      "foo.m4a",
      Mp4Builder::new()
        .tag(*b"\xa9alb", "qux")
        .tag(*b"\xa9ART", "baz")
        .tag(*b"\xa9nam", "bar")
        .pair_tag(*b"disk", 1, 0)
        .pair_tag(*b"trkn", 1, 1)
        .frame_count(2)
        .audio_track(0x40)
        .build(),
    )
    .write(
      "filepack.yaml",
      "
        creator: baz
        title: qux
        media:
          type: audio
          items:
            - path: foo.m4a
      ",
    )
    .arg("create")
    .stderr(
      "
        error: invalid audio track `foo.m4a`
               └─ `disk` tag is missing disc total
      ",
    )
    .failure();
}

#[test]
fn create_rejects_m4a_with_unsupported_codec() {
  Test::new()
    .write(
      "foo.m4a",
      Mp4Builder::new()
        .tag(*b"\xa9alb", "qux")
        .tag(*b"\xa9ART", "baz")
        .tag(*b"\xa9nam", "bar")
        .pair_tag(*b"disk", 1, 1)
        .pair_tag(*b"trkn", 1, 1)
        .frame_count(2)
        .audio_track(0x6b)
        .build(),
    )
    .write(
      "filepack.yaml",
      "
        creator: baz
        title: qux
        media:
          type: audio
          items:
            - path: foo.m4a
      ",
    )
    .arg("create")
    .stderr(
      "
        error: invalid audio track `foo.m4a`
               ├─ failed to decode MP4
               └─ unsupported audio codec `MP3`
      ",
    )
    .failure();
}

#[test]
fn create_rejects_metadata_deco_without_yaml() {
  Test::new()
    .touch("README.md")
    .write(
      "filepack.yaml",
      "
        title: Foo
        readme: README.md
      ",
    )
    .arg("create")
    .success()
    .remove_file("filepack.yaml")
    .args(["create", "--force"])
    .stderr("error: metadata `metadata.filemeta` already exists\n")
    .failure();
}

#[test]
fn create_rejects_mp3_missing_track_total() {
  Test::new()
    .write(
      "foo.mp3",
      Mp3Builder::new()
        .tag("TALB", "qux")
        .tag("TIT2", "bar")
        .tag("TPE1", "baz")
        .tag("TPOS", "1/1")
        .tag("TRCK", "1")
        .frames(1)
        .build(),
    )
    .write(
      "filepack.yaml",
      "
        creator: baz
        title: qux
        media:
          type: audio
          items:
            - path: foo.mp3
      ",
    )
    .arg("create")
    .stderr(
      "
        error: invalid audio track `foo.mp3`
               └─ `TRCK` tag is missing track total
      ",
    )
    .failure();
}

#[test]
fn create_rejects_unknown_license() {
  Test::new()
    .write(
      "filepack.yaml",
      "
        rights:
          license: foo
      ",
    )
    .arg("create")
    .stderr(
      "
        error: failed to deserialize metadata at `filepack.yaml`
               └─ rights.license: unknown SPDX license identifier `foo` at line 2 column 12
      ",
    )
    .failure();
}

#[test]
fn create_rejects_web_packages_unless_unstable() {
  Test::new()
    .write(
      "filepack.yaml",
      "
        media:
          type: web
      ",
    )
    .touch("static/index.html")
    .arg("create")
    .stderr("error: unstable feature `web-packages` requires `--unstable`\n")
    .failure();
}

#[test]
fn create_requires_index_html_in_web_packages() {
  Test::new()
    .unstable()
    .write(
      "filepack.yaml",
      "
        media:
          type: web
      ",
    )
    .arg("create")
    .stderr("error: file referenced in metadata missing: `static/index.html`\n")
    .failure();
}

#[test]
fn create_requires_manifest_not_exist_before_generating_thumbnails() {
  Test::new()
    .write("foo.jpg", image(1280, 1280, ImageFormat::Jpeg))
    .write("filepack.yaml", "artwork: foo.jpg")
    .touch("manifest.filepack")
    .arg("create")
    .stderr(
      "error: manifest `manifest.filepack` already exists, use `filepack update` to update it or \
      `--force` to overwrite it\n",
    )
    .assert_absent("thumbnails")
    .failure();
}

#[test]
fn create_succeeds_with_valid_metadata() {
  Test::new()
    .touch("content")
    .write("cover.png", image(1, 1, ImageFormat::Png))
    .touch("README.md")
    .touch("COLOPHON.md")
    .write(
      "filepack.yaml",
      "
        title: Foo
        time: 2024-01-01
        language: en
        artwork: cover.png
        readme: README.md
        package:
          colophon: COLOPHON.md
      ",
    )
    .arg("create")
    .success()
    .arg("verify")
    .stderr("successfully verified 6 files totaling 287 bytes\n")
    .success();
}

#[test]
fn create_validates_metadata_before_generating_thumbnails() {
  Test::new()
    .write("foo.jpg", image(1280, 640, ImageFormat::Jpeg))
    .write("filepack.yaml", "artwork: foo.jpg")
    .arg("create")
    .stderr("error: artwork `foo.jpg` is 1280×640 but must be square\n")
    .assert_absent("thumbnails")
    .failure();
}

fn image(width: u32, height: u32, image_format: ImageFormat) -> Vec<u8> {
  let mut buffer = Cursor::new(Vec::new());
  gradient(width, height)
    .write_to(&mut buffer, image_format)
    .unwrap();
  buffer.into_inner()
}

fn image_alpha(width: u32, height: u32, alpha: u8, image_format: ImageFormat) -> Vec<u8> {
  let mut buffer = Cursor::new(Vec::new());
  gradient_alpha(width, height, alpha)
    .write_to(&mut buffer, image_format)
    .unwrap();
  buffer.into_inner()
}

#[test]
fn metadata_deco_already_exists() {
  Test::new()
    .write("filepack.yaml", "title: Foo")
    .touch("metadata.filemeta")
    .arg("create")
    .stderr("error: metadata `metadata.filemeta` already exists, use `--force` to overwrite it\n")
    .failure();
}

#[test]
fn metadata_deco_force() {
  Test::new()
    .write("filepack.yaml", "title: Foo")
    .touch("metadata.filemeta")
    .args(["create", "--force"])
    .success()
    .arg("verify")
    .stderr_regex("successfully verified .*")
    .success();
}

#[test]
fn metadata_subcommand_case_variant_error() {
  Test::new()
    .touch("foo/METADATA.FILEMETA")
    .current_dir("foo")
    .arg("metadata")
    .stderr("error: expected `metadata.filemeta` but found case mismatch `METADATA.FILEMETA`\n")
    .failure()
    .args(["metadata", "foo"])
    .stderr("error: expected `metadata.filemeta` but found case mismatch `METADATA.FILEMETA`\n")
    .failure();
}

#[test]
fn metadata_subcommand_defaults_to_current_directory() {
  Test::new()
    .write("filepack.yaml", "title: Foo")
    .arg("create")
    .success()
    .arg("metadata")
    .stdout(
      r#"
        {
          "title": "Foo"
        }
      "#,
    )
    .success();
}

#[test]
fn metadata_subcommand_path_is_directory() {
  Test::new()
    .write("pkg/filepack.yaml", "title: Foo")
    .args(["create", "pkg"])
    .success()
    .args(["metadata", "pkg"])
    .stdout(
      r#"
        {
          "title": "Foo"
        }
      "#,
    )
    .success();
}

#[test]
fn metadata_subcommand_path_is_file() {
  Test::new()
    .write("pkg/filepack.yaml", "title: Foo")
    .args(["create", "pkg"])
    .success()
    .args(["metadata", "pkg/metadata.filemeta"])
    .stdout(
      r#"
        {
          "title": "Foo"
        }
      "#,
    )
    .success();
}
