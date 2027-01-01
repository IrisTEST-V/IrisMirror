## IrisMirror 0.1.11 · Windows 11 25H2 x64

[Download IrisTrayMirror.exe](https://github.com/IrisTEST-V/IrisMirror/releases/download/v0.1.11/IrisTrayMirror.exe) · [Русская инструкция](https://github.com/IrisTEST-V/IrisMirror/blob/v0.1.11/README.ru.md)

Keep the hidden icons, language and Quick Settings controls next to the native clock on secondary Windows taskbars. Exit any previous instance before starting this portable build.

- Clock placement now updates while the source pixels are unavailable.
- The mirror reserves additional space when the main tray grows.
- Fullscreen detection now covers borderless photo viewers that appear before gaining focus.

**Что изменилось**  
Зеркало реагирует на изменение ширины области часов отдельно от захвата значков. Добавлена проверка полноэкранных окон без фокуса. Для обновления завершите предыдущий процесс и запустите новый EXE.

**Known limits**  
The Windows flyouts are shared. A short flash on the primary display remains possible. The executable is unsigned. Verify its [SHA-256](https://github.com/IrisTEST-V/IrisMirror/blob/v0.1.11/release/SHA256SUMS) before launch. See [test results](https://github.com/IrisTEST-V/IrisMirror/blob/v0.1.11/docs/TESTING.md) for the tested configuration.
