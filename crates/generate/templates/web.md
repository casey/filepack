Web
===

The Filepack server responds to the following web routes:

| method | path | description |
|--------|------|-------------|
%% for (path, page) in self.pages {
%%   for (method, endpoint) in &self.routes[*path].methods {
{{ Row((
  method,
  route_link(path, page),
  &endpoint.description,
)) }}
%%   }
%% }

And the following fallback routes, if no other route matches:

| method | path | description |
|--------|------|-------------|
| GET | `/{fingerprint}` | Redirect to [`/package/{fingerprint}`](web/package-package.md) |
| GET | `/{hash}` | Redirect to [`/directory/{hash}`](web/directory-hash.md) for directories and [`/file/{hash}`](web/file-hash.md) otherwise |
| GET | `/{invite}` | Redirect to [`/register/{invite}`](web/register-invite.md) |
| GET | `/{key}` | Redirect to [`/key/{key}`](web/key-key.md) |
| GET | `/{number}` | Redirect to [`/package/{number}`](web/package-package.md) |
| GET | `/{revision}` | Redirect to [`/package/{revision}`](web/package-package.md) |
| GET | `/{signature}` | Redirect to [`/package/{revision}`](web/package-package.md) for the signed revision |
| GET | `/{name}` | Redirect to `/{name}/` if a web package is mounted with `name` |
| GET | `/{name}/` | Serve `static/index.html` of mounted web package with `name` |
| GET | `/{name}/{*path}` | Serve file at `static/{path}` of mounted web package with `name` |
