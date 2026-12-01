# Third-party modules

The generator builds these module sources into its binary (`gen/src/bundled.rs`).

`Bags.tla` is the TLA+ standard module from the TLA+ tools
(https://github.com/tlaplus/tlaplus), with one line added: `EXTENDS TLC`
(line 18). `tla2tools/TLCExt.tla` and `tla2tools/Randomization.tla` are
unmodified copies of the standard modules in `tla2tools.jar` v1.8.0 (rev
`40a7882`) from the same repository. They are distributed under the following
license:

```
MIT License

Copyright (c) 199? HP Corporation
Copyright (c) 2003 Microsoft Corporation
Copyright (c) 2023 Linux Foundation

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

```

`CommunityModules/*.tla` are unmodified copies of the non-theorem modules of
CommunityModules (https://github.com/tlaplus/CommunityModules) at commit
`cbf7a66`, distributed under the MIT license in `CommunityModules/LICENSE`
(Copyright (c) 2019 TLA+).
