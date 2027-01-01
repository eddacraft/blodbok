# blodbok 0.2.0-preview.4 for Linux x86-64

This Blood preview requires glibc. Use it only with trusted projects whose files can be public. A draft can still publish its media. Mermaid workers inherit your permissions, and local process monitors may see encoded diagram source.

Run these commands from the extracted directory.

```sh
./blodbok --version
./blodbok demo handbook
./blodbok check handbook
./blodbok build handbook
python3 -m http.server 8000 --directory handbook/dist
```

Open [the local manual](http://localhost:8000/) and press Ctrl+C to stop the Python server. To create a new project, run `./blodbok init my-docs` followed by `./blodbok build my-docs`.

See the [live manual](https://eddacraft.github.io/blodbok/), [tagged source](https://github.com/eddacraft/blodbok/tree/v0.2.0-preview.4) and [security policy](https://github.com/eddacraft/blodbok/security/policy). Live reload and governed publishing require the separate Rust compatibility build.

Keep the licence and notice files with the executable.
