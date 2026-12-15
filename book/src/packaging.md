Packaging
=========

Welcome to the Filepack Packaging Guide!

Filepack packages are a complex format with rich metadata. We hope that the
experiences that can be built on top of structured packages with high quality
metadata will make the effort of packaging worth it, and that this guide can
help make the process as easy as possible.

Each section of this guide is a step in the packaging workflow. Some steps are
optional, but make sure to at least skim each section so you don't miss any
features or ways to improve your packages.

This guide assumes you are working in the terminal and have the `filepack`
binary installed. See [Installation](installation.md) for installation
instructions.

If you encounter a bug, unclear docs, or want to request a new feature, please
feel free to [open an issue](https://github.com/casey/filepack/issues/new) on
[GitHub](https://github.com/casey/filepack). There are a huge number of features
that could be added to Filepack, including support for more media types and file
formats, additional metadata fields, and different ways of sharing packages.
User feedback is vital in helping to decide what to implement.

Content
-------

First select the content that you want to package.

Content of any kind may be packaged, but Filepack supports media-specific
metadata for audio, documents, images, and video. This metadata enables features
like audio playback, video playback, and image previews. Check out
[Media](media.md) for supported media types and file formats.

If you're packaging a type of media that is not yet supported, such as an
executable, font, or ROM, or an unsupported file type within an existing media
type, please [open an issue!](https://github.com/casey/filepack/issues/new)
Filepack aims to support every form of media imaginable.

Layout
------

Assemble the content you want to package into a directory. "Directory" and
"folder" are synonymous, with "folder" being the GUI metaphor, and "directory"
being the lower-level primitive.

The files and subdirectories in a Filepack package should be organized and named
so that they are easy to understand and navigate, even without referring to the
metadata.

The directory that contains the package is the "package root" or "package root
directory".

Metadata
--------

Metadata is generated from a template named `filepack.yaml`, as well as
automatically extracted from files it references. This metadata is converted to
deco and saved to `metadata.filemeta`, the authoritative source of package
metadata.

Create `filepack.yaml` in the package root. See [Metadata](metadata.md) for an
example metadata template.

Metadata is optional, so creating `filepack.yaml` can be skipped. However,
metadata is often useful, if only for your own organization and records, so
consider creating it, even if the package is only for your own use.

By default, the metadata template is included in the package, so that package
metadata can be easily updated and regenerated. Treat it as having the same
audience as the rest of the package content.

The `package` field contains information about the package itself, as opposed to
its content. So if you're packaging a book, information about the book, such as
its title, creator, and language, would go at the top level, and information
about the package, such as the creator, in this case you, how it was scanned, or
how it was acquired, would go under the `package` field.

`description` fields are for single-line, plain-text descriptions. Longer
descriptions should be written to files, with the filename in the `readme` or
`package.colophon` field, depending on whether it concerns the content or the
package itself.

Supported `language` codes may be printed:

```sh
filepack languages
```

`time` fields support year or day precision. Please
[open an issue](https://github.com/casey/filepack/issues/new) if you require a
different precision.

Media
-----

The `media` field of `filepack.yaml` contains media-specific metadata. The
`type` field declares what type of media it is, and for media like audio or
images, the `items` field lists the media files in the package. Adding `media`
metadata enables features like preview and playback in the Filepack server, and
comprehensive per-file metadata is automatically extracted from media items,
such as resolution, sample rate, and codec.

Packages with `media` set may not have files that are not listed in the
metadata. Such files are effectively invisible, as apps like the Filepack server
have no useful way of surfacing them in the interface. Please
[open an issue](https://github.com/casey/filepack/issues/new) if you run into
this limitation, to discuss your use case and how it can be supported.

Tagging
-------

Filepack automatically extracts metadata from media item tags.

Tags are required for audio, and optional for all other media types. Consider
tagging all media items, since tagging can improve the user experience in file
explorers and media players.

See [Media](media.md) for supported tags and example tagging commands.

Assets
------

Packages may include assets, such as package artwork or video placeholder
images.

The `artwork` field contains the filename of the package artwork. It must be an
image whose width and height are equal.

The `placeholder` field of video media items contains the filename of a
placeholder image. It is used as the preview image on `/package` for that video,
as well as the `poster` attribute on the `/item` page, which is displayed before
the video begins playing. It should be an image file with the same resolution as
the video.

You may want to use [FFmpeg](https://www.ffmpeg.org/) to extract placeholder
images. For example, to extract the frame at 12 minutes 34 seconds and 467
milliseconds from `input.mp4` and write it to `input.jpg`:

```sh
ffmpeg -ss 00:12:34.467 -i input.mp4 -frames:video 1 input.jpg
```

Image assets should use their original and highest quality. When packages are
created, unless `--no-generate` is passed, thumbnails are generated for all
image assets. Thumbnails are used by the server for efficiency when the full
resolution of the original image is unnecessary. Thumbnails whose file size is
larger than the original image are omitted.

Creation
--------

Create your package by running:

```sh
filepack create
```

This writes file and directory hashes to the package manifest in
`manifest.filepack`, and is the only required step for creating a package.

Use `--ignore` to omit files and directories from the package:

```sh
filepack create --ignore .git
```

Fingerprint
-----------

Print the package fingerprint:

```sh
filepack fingerprint
```

The fingerprint is a string starting with `package1…` which uniquely identifies
the content of the package. If the package changes, including any files,
filenames, metadata, or derived assets, the fingerprint will change.

Revision
--------

Print the package revision hash:

```sh
filepack revision
```

The revision hash is a string starting with `revision1…` which commits to the
fingerprint and the previous revision hashes. In this way it commits to both the
contents of the package and its history. If either the package fingerprint or
the revision history changes, the revision hash will change.

Update
------

After a package has been created it can be updated:

```sh
filepack update
```

Updating a package updates the manifest with a new revision reflecting any
changes made to the package.

There are two limitations of Filepack which complicate the construction of the
new revision. The first is that Filepack does not store previous package
revisions locally. The second is that the Filepack server only accepts uploads
of revisions whose parents have already been uploaded.

Filepack thus endeavors to avoid the situation where you have a package with the
following history:

- C: Current revision, not on server.
- B: Parent revision, not on server.
- A: Grandparent revision, on server.

To upload C, the server requires B to already have been uploaded. However, since
Filepack does not store previous revisions, B no longer exists locally.

Filepack tracks which servers have which revisions in `.filepack/state.json` in
the package root. The current state can be printed with:

```sh
filepack state
```

To avoid creating revisions which cannot be uploaded, `filepack update` creates
revisions with the following rules:

- If the package has not changed, no new revision is created.

- If the package has changed, and `state.json` shows that the current revision
  has never been uploaded, the new revision uses the parents of the current
  revision, replacing it and effectively rewriting the current revision.

- If the package has changed and `state.json` shows that the current revision
  has been uploaded, the new revision uses the current revision as its parent,
  extending the chain of revisions.

After creating a revision you wish to publish, it should be uploaded to all
servers before creating the next revision. `filepack upload` will print a
warning if the current revision has not been uploaded to all servers.
`filepack forget` can be used to silence the warning by forgetting a server.

If you need to upload a revision that no longer exists locally, download it from
a server that has it with:

```sh
filepack download --server <SERVER> --revision <REVISION> <DIRECTORY>
```

And upload it to the server that needs it with:

```sh
filepack upload --server <SERVER> --number <PACKAGE_NUMBER> <DIRECTORY>
```

Lints
-----

Filepack supports a wide variety of lints that check for potential problems with
your package.

You can print supported lints with:

```sh
filepack lints
```

Related lints are collected into named lint groups, such as `all`, which
includes all lints. Individual lints and lint groups may be enabled with
`--deny NAME` and disabled with `--allow NAME`. Individual lints may also be
expected with `--expect NAME`, which allows the lint if it is triggered and
produces an error if it is not. Using `--expect` instead of `--allow` helps you
keep your allowed lints accurate.

Enabling all lints is a great way to learn about Filepack features and how to
improve your packages.

Update the package, this time with all lints enabled:

```sh
filepack update --deny all
```

`filepack` will fail with a hopefully informative error message telling you what
went wrong, including the name of the lint in brackets. The lint can be fixed,
or disabled by adding `--allow NAME` to the `filepack` invocation.

Lints may not apply to your package at all. For example, the `media-missing`
lint complains if your package does not have `media` metadata. However, your
package may not contain media, or may contain an unsupported media type, in
which case there is no sensible way to satisfy the lint.

Expected lints may be configured in `filepack.yaml` under `lints.expect`:

```yaml
lints:
  expect:
  - media-missing
```

Signing
-------

Packages may be signed, allowing authenticity to be verified in addition to
integrity. When verifying a package against a hash or a manifest we are
verifying integrity: Has the package been tampered with? When verifying a
package against a signature we are verifying authenticity: Was this package
vouched for by a particular person?

Signing involves three new types of objects: private keys, public keys, and
signatures.

Your private key should be kept secret. Anyone who has a private key can create
signatures for it. Private keys begin with `private1…`.

Your public key is used to verify the signatures that you create and does not
need to be kept secret. Public keys begin with `public1…`.

Signatures can be used, along with a package and a public key, to verify that
the package was signed by the person who holds the private key from which the
public key was derived.

If you keep your private key secure, you can create and sign packages and anyone
with your public key can verify that the package was created by you, even if
they get the package from an untrusted third party.

Generate a private key and public key, also called a key pair, named
`master.private` and `master.public`:

```sh
filepack keygen
```

Private keys are stored in `~/.filepack/keychain` by default. See
[Configuration](configuration.md) for details.

Sign the package you created in the previous steps:

```sh
filepack sign
```

To sign a package during creation:

```sh
filepack create --sign
```

Or during an update:

```sh
filepack update --sign
```

To print your public key for verification:

```sh
filepack key
```

Signatures identify a package by revision hash, which commits to the package
fingerprint. If you update the package and its fingerprint or revision changes,
old signatures will not be valid for the new package.

`filepack update` will automatically sign the new revision with all keys that
signed the old revision, or error if a key that signed the old revision is
missing from the keychain.

Individual signatures may be removed with:

```sh
filepack unsign --key <KEY>
```

And all signatures may be dropped with:

```sh
filepack unsign --all
```

Regenerate
----------

Regenerate the package after any changes and with all options above:

```sh
filepack update --deny all
```

Add `--allow NAME` to disable lints.

Preview
-------

The best way to preview your package is by uploading it to a local server.

Start a server listening on `127.0.0.1:8000` with writes enabled:

```sh
filepack serve --http-port 8000 --unrestricted-writes
```

Upload the package:

```sh
filepack upload --no-revision --server 127.0.0.1:8000
```

Then visit the printed link to view the uploaded package, check for errors, and
ensure that it displays properly.

Click the `media` link on the `/package` page to see extracted media metadata.

The `--no-revision` flag uploads the package by fingerprint, which does not
require that any previous revisions exist on the destination server.

Upload
------

When you're happy with your package you're ready to publish it to a Filepack
server. To upload to the fictitious `example.com` server and authorize with your
`master` key pair:

```sh
filepack upload --auth master --server example.com --new
```

The package may be regenerated and a new revision published to the same package
number with:

```sh
filepack upload --auth master --server example.com
```

State
-----

After uploading, the uploaded package number and revision hash will be saved to
`.filepack/state.json` in the package root.

The current state can be printed with:

```sh
filepack state
```

The state entry for a server can be removed with:

```sh
filepack forget --server <SERVER>
```

Download
--------

To download your package from the fictitious `example.com` server to the `foo`
directory:

```sh
filepack download --revision <REVISION> --server example.com foo
```

The `filepack download` command verifies the package being downloaded against
the provided revision, making it possible to download packages from untrusted
servers and be assured that the downloaded contents match the revision.

Download can also download packages by fingerprint or individual files by hash.

Share
-----

A Filepack package is just a directory of files, so it can be shared without a
server. Stick it on a thumb drive, blast it out over BitTorrent, or share it
with a Dropbox link.

Packages obtained without using `filepack download` can be verified by
fingerprint:

```sh
filepack verify --fingerprint <FINGERPRINT>
```

Or by signature:

```sh
filepack verify --key <PUBLIC_KEY>
```
