Server
======

The package server can be started with `filepack serve`. A demo server is
available at [filepack.com](https://filepack.com).

The server has a web frontend that can be used to browse packages, as well as an
API for uploading and downloading packages.

See [API](api.md) and [Web](web.md) for documentation of the API and web routes.

The server responds to requests for `/{fingerprint}`, `/{number}`,
`/{revision}`, and `/{signature}` which redirect to
[`/package/{package}`](web/package-package.md), `/{key}` which redirects to
[`/key/{key}`](web/key-key.md), and `/{hash}` which redirects to
[`/directory/{hash}`](web/directory-hash.md) for directories and
[`/file/{hash}`](web/file-hash.md) otherwise, and can be used as convenient
shortcuts.

Authorization
-------------

By default, the Filepack server listens on `127.0.0.1:80` and allows reads but
not writes. Anyone who can reach the server can browse and download packages.

### Admin Access

Writes using the API, including uploading and deleting packages, can be allowed
with `--unrestricted-writes` or `--admin-key`.

The `--unrestricted-writes` flag allows write access without authorization,
which includes uploading packages and issuing invites.

The `--admin-key` option, along with `--domain`, can be used to authorize write
access by public key. The holder of the admin private key may authorize requests
by including a tagged-hex [bearer token](hex/token.md) with their requests in
the `Authorization` header.

Bearer tokens contain a domain, which must match the server's `--domain`; a
timestamp, which must be current; a method, which must match the method of the
request; and a path, which must match the path and query string of the request.

Although bearer tokens are scoped to domain, method, and path, they can be
replayed while valid. As such, `filepack` commands with `--auth` will refuse to
run unless the connection to the server is over loopback or HTTPS.

### User Accounts

Starting the server with `--private` makes authorization required for all
requests, except those needed to create an account and log in.

The server must serve HTTPS or have the domain `localhost` to issue invites and
enable user accounts, to protect invites and sessions from being transmitted
over the internet without encryption.

To browse the web frontend, an account is required. Invite links, which expire
after seven days, can be created with:

```sh
filepack invite --auth <KEY> --server <SERVER> <LABEL>
```

Where `<LABEL>` is a unique string that identifies the invite.

Users may use an invite link to select a username and create an account.
Currently, passkeys are the only supported authentication method. Changing the
server's domain will cause passkey logins to fail, leaving users unable to
access the server.

Users may add a public key to their account on `/account`, which can then be
used to upload packages using `filepack upload`.

Users may be listed with:

```sh
filepack users --auth <KEY> --server <SERVER>
```

Cross-Origin Requests
---------------------

The Filepack server rejects cross-origin browser requests with methods other
than `GET`, `HEAD`, or `OPTIONS`. Requests are cross-origin when indicated by
the `Sec-Fetch-Site` header, or the `Origin` header when `Sec-Fetch-Site` is
absent.

Server responses include `Cross-Origin-Resource-Policy: same-origin` and
`Content-Security-Policy: frame-ancestors 'self'`, which forbid cross-origin
embedding.

DNS Rebinding
-------------

The Filepack server protects against
[DNS rebinding](https://en.wikipedia.org/wiki/DNS_rebinding) by requiring that
request `Host` headers match `localhost`, one of the server's configured
domains, or be an IP address.

The `--domain` option can be used to add a domain that the Filepack server
accepts in the `Host` header, and is necessary whenever the server is accessed
with a hostname other than `localhost`.

HTTPS
-----

The Filepack server can request a
[TLS certificate](https://en.wikipedia.org/wiki/Transport_Layer_Security) from
[Let's Encrypt](https://letsencrypt.org/) using the
[ACME](https://en.wikipedia.org/wiki/Automatic_Certificate_Management_Environment)
protocol.

To serve HTTPS on port 443, request a TLS certificate for `example.com`, and
redirect requests on port 80 to port 443:

```sh
filepack serve --address 0.0.0.0 --domain example.com --https --redirect-http-to-https
```

ACME TLS certificates are stored in `acme-cache/` in the
[Data Directory](configuration.md#data-directory).

Responses served over HTTPS include
`Strict-Transport-Security: max-age=31536000`. If you serve a domain over HTTPS
and then later switch to HTTP, browsers that have previously visited using HTTPS
will refuse to connect.

Storage
-------

Server state, including the database, ACME cache, uploaded files, and incomplete
files, as well as the keychain containing admin keys, is stored in the
[Data Directory](configuration.md#data-directory).

The database is stored in `database.redb` and uses
[redb](https://github.com/cberner/redb).

ACME TLS certificates are cached in `acme-cache/`.

Uploaded files are stored in `files/{hash}`, where hash is the
[tagged-hex BLAKE3 hash of the file contents](hex/hash.md).

Uploads are written to temporary files in `incoming/` and atomically moved to
`files/{hash}` upon completion.

There is no disk quota. Anyone with write access can fill a server.

API
---

API routes begin with `/api`. See [API](api.md) for details.

Typed request and response bodies are encoded with [deco](deco.md).

The optional `Filepack-API-Version` header may be included with API requests. If
included, the value should be the version of the Filepack API that the client
supports. If omitted, requests are treated as having `Filepack-API-Version: 0`.
Requests with an unsupported API version return 400.

API responses include a `Filepack-API-Version` header with the server's maximum
supported API version.

The only supported API version is `0`.

Caching
-------

All routes that return hashed files include an `ETag` header whose value is the
tagged-hex [hash](hex/hash.md) of the file as a strong entity tag. These routes
also respect the `If-None-Match` header for `GET` and `HEAD` requests, including
range requests, and will return a `304 Not Modified` with no body if the
`If-None-Match` header entity tag matches the response `ETag` header.

Immutable routes return `Cache-Control: public, max-age=31536000, immutable`
with successful responses. Immutable routes are those whose path contains a hash
which commits to the response. Note that web routes, such as
`/package/{fingerprint}`, are not immutable, since the HTML served may change,
for example if `filepack` is updated.

Package Numbers and Revisions
-----------------------------

When a client uploads a package to the server, it uploads a
[revision](deco/revision.md), similar to a
[Git](https://en.wikipedia.org/wiki/Git) commit.

Revisions have a `package` field containing a package fingerprint, and a
`parents` field containing a set of parent revision hashes.

Uploaded packages are assigned sequential package numbers starting from one.
Deleted package numbers are not reused.

A revision with a number is a head, and a revision with no parents is a root.

Newly uploaded packages are assigned numbers and are thus heads. When a new
revision of the same package is published, the package number is updated to
point at the new revision, whose parents field contains the hash of the old head
revision.

Server URLs
-----------

Commands like `filepack upload` which take server URLs also accept IP addresses
and domains without a scheme. IPs and `localhost` use `http://`; all other
domains use `https://`.

Uploading Packages
------------------

Packages can be uploaded to the server with
[`filepack upload`](commands/filepack-upload.md). Uploading a package uploads
the package content, the current revision, as well as signatures over the
current revision.

Revisions with parents that do not exist on the server cannot be uploaded, to
ensure that there are no gaps in package history.

`filepack upload` actually performs four distinct operations: package creation,
update, replacement, and preview.

After successfully creating, updating, or replacing a package on the server, the
package number and new head for that server are recorded in a state entry in
`.filepack/state.json` in the package root. `--number <PACKAGE_NUMBER>` can be
used to override the state entry for the destination server.

The current package state can be printed with
[`filepack state`](commands/filepack-state.md).

The state entry for a server can be removed with
[`filepack forget`](commands/filepack-forget.md).

### Package Creation

A new package can be uploaded with:

```sh
filepack upload --server <SERVER> --new
```

Package creation assigns a new package number to the current revision.

### Package Update

A previously uploaded package may be updated with:

```sh
filepack upload --server <SERVER>
```

The server head must be the first parent of the current revision.

If no state entry for the destination server exists, use `--number` to pass the
package number to update:

```sh
filepack upload --server <SERVER> --number <PACKAGE_NUMBER>
```

If two clients race to update the same package, the server will accept the first
and reject the second with `409 Conflict`.

### Package Replacement

Package replacement makes an existing package number point at a new revision,
making the old revision and its parents collectable by `filepack gc` if they are
not reachable from any of the server's heads.

A previously uploaded package can be replaced with:

```sh
filepack upload --server <SERVER> --replace
```

If no state entry for the destination server exists, use `--number` to pass the
package number to replace:

```sh
filepack upload --server <SERVER> --replace --number <PACKAGE_NUMBER>
```

The parent revisions of the replacement must already be present on the server.

### Package Preview

The contents of a package can be uploaded for preview with:

```sh
filepack upload --server <SERVER> --no-revision
```

This uploads the package content, but does not create a revision or assign a
package number. This allows packages with parents of the current revision that
do not exist on the destination server to be uploaded. The uploaded package can
be previewed by visiting `/package/<FINGERPRINT>`. Packages which are uploaded
with `--no-revision` do not have a package number and are eligible for garbage
collection if they are not reachable by any head.

### Upload API

Package uploads are content-addressed and bottom up.

Files, directories, revisions, and signatures are uploaded using
[`PUT /api/file/{hash}`](api/file-hash.md#put).

Directories are verified using
[`POST /api/directory/{hash}`](api/directory-hash.md#post), which requires that
all files have been uploaded, all subdirectories have been verified, and package
metadata in that directory is valid.

The package is verified using
[`POST /api/package/{fingerprint}`](api/package-fingerprint.md#post), which
requires that the package root directory has already been verified.

The revision is verified and the package number obtained using
[`POST /api/revision/{revision}`](api/revision-revision.md#post), which requires
that the package has been verified and the revision has been uploaded and is
valid.

Finally, signatures are verified using
[`POST /api/signature/{hash}`](api/signature-hash.md#post), which requires that
the revision has been verified and the signature has been uploaded and is valid.

Downloading Packages
--------------------

Packages and files may be downloaded from the server with
[`filepack download`](commands/filepack-download.md).

`filepack download` verifies the hash of all files it downloads, so servers do
not need to be trusted, as long as the client has a known-good package
fingerprint, revision hash, or file hash.

Downloading a package by revision also downloads any signatures for that
revision uploaded to the server, and the presence of a valid signature by a
public key or key name can be asserted with the `--key <KEY>` option.

Deleting Packages
-----------------

Packages may be deleted from the server with
[`filepack delete`](commands/filepack-delete.md).

Garbage Collection
------------------

Deleting a package causes the package number to no longer point to a package,
and replacing a package causes the number to point to a different package. These
packages are still served by fingerprint and revision hash, and their files are
not immediately removed from the server.

After a package is deleted or replaced, running `filepack gc` will remove all
revisions, signatures, packages, directories, and files which are not reachable
from the current heads or mounted packages.

Previous versions of updated packages are still reachable from the parent
revisions of the new head revisions, and will continue to be served by
fingerprint and revision hash.

If a file uploaded with `filepack upload --file` is not reachable from any
package head, it will be deleted by the next run of `filepack gc`.

Web Packages
------------

Arbitrary web content can be hosted on a Filepack server using mounted web
packages.

Web packages contain web content with a `static/index.html` entry point. They
are [currently unstable](unstable-features.md) and will be rejected for upload
unless the server is started with unstable features enabled.

By default, web packages are not mounted. Uploaded web packages can be viewed
and browsed at `/package/{package}`, but all active content, including HTML and
JavaScript, is served with `Content-Security-Policy: sandbox`, a non-active
`Content-Type` such as `text/plain;charset=utf-8` or `application/octet-stream`,
and `X-Content-Type-Options: nosniff`.

Web packages can be mounted with:

```sh
filepack serve --mount <PACKAGE>
```

When mounted, `/mount/{package}/`, where `package` is a mounted package
fingerprint, revision hash, or number, returns `static/index.html` of the
mounted package, and `/mount/{package}/{path}` returns the package file at
`static/{path}`.

Mounted files are served unsandboxed from the server origin with unrestricted
content types, including `text/html` and `text/javascript`, guessed from file
extensions. On servers with user accounts, mounted packages run with the
logged-in user's session. Furthermore, packages mounted by number serve the
latest version of the package. On a world-writable server, anyone may update the
package, causing arbitrary HTML and JavaScript to be served from the server
origin. Make sure you understand the consequences of this and only mount
packages you trust, and only mount packages by number on servers with restricted
write access.

Mounts may optionally be given a name with `--mount PACKAGE:NAME`, in which case
they are also served under `/{NAME}/`. Built-in routes take precedence over
mounts.

This book is served as a web package, mounted at
[filepack.com/book/](https://filepack.com/book/).

Copyright
---------

The `--copyright` option can be used to display a copyright notice at the bottom
of the home, login, and registration pages:

```sh
filepack serve --copyright copyright.txt
```
