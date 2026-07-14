# CLAUDE.md — mcp-setup-rs

Записная книжка по этому крейту. Дополняй её, когда узнаёшь что-то новое об устройстве или
ловушках. Не давай ей протухнуть.

## Что это

Библиотека, которая регистрирует **локальный stdio MCP-сервер** в конфигах AI-агентов и умеет
корректно его удалять. Извлечена из `filesystem-mcp-rs` (там был модуль `src/mcp_setup/`), чтобы
переиспользоваться всеми нашими MCP-серверами.

Потребители (git+ssh зависимость):
- `cgprojs/filesystem-mcp-rs`
- `cgprojs/shotgrid-mcp-rs`

## Устройство

```
src/mcp_setup.rs   lib root (путь задан в [lib] path)
  types.rs         Scope / SetupContext / InstallPlan / отчёты. Один Scope на все клиенты.
  host.rs          HostSpec (что хост о себе сообщает) + install/uninstall/status
  client.rs        trait McpClient + ContextFile (где агент читает свои правила)
  json_client.rs   ДВИЖОК всех JSON-клиентов: merge/backup/unmerge. Единственное место с логикой.
  json_merge.rs    примитивы JSON + EntryStyle (диалекты entry) + вложенный parent_path
  clients/mod.rs   РЕЕСТР: каждый JSON-клиент = одна const. Новый клиент = запись + строка в all()
  clients/codex.rs единственный не-JSON клиент (TOML + `codex mcp add`)
  hints.rs         управляемый markdown-блок в CLAUDE.md/AGENTS.md/...
  marked_md.rs     маркеры begin/end, сохранение пользовательских заметок
  manifest.rs      ~/.mcp-setup/manifests/* — чем доказываем, что запись наша
  docs.rs          HintDocs: markdown ОТ ХОСТА (крейт не знает, что делает твой сервер)
  cli.rs           готовые clap-сабкоманды install/uninstall/status + таблица
```

## Ключевые инварианты (не ломать)

- **Право собственности**: `env.MCP_SETUP_INSTALL_ID` в каждой нашей записи + манифест. Удаляем
  только своё. Чужая запись под нашим ключом → `McpKeyConflict`, а не тихая перезапись.
- **Агент не установлен → skip**, а не создание `~/.<agent>/`. Не выдумываем пользователю агентов.
- **Бэкап перед любой записью** (timestamped, рядом с файлом).
- **В context-файле переписываем только свой managed-блок**, заметки пользователя выживают.
- **Пустые `HintDocs` → context-файл не трогаем вообще.**
- Повторный install с теми же настройками ничего не пишет (`changed = false`).

## Ловушки

- Edition 2024 (нужен let-chains). Хосты могут быть на 2021 — это нормально, edition пер-пакетный.
- let-chains работают только в условиях `if`/`while`, не в `let x = a && let ...` (ловил ошибку).
- Codex на Windows — это `.cmd`-шим, поэтому запускаем через `cmd /C codex`.
- `MCP_SETUP_FORCE_CODEX_TOML=1` — не дёргать `codex` CLI (тесты и детерминированная запись).
- Манифесты старого формата читаются через `#[serde(alias)]` на `hints_file`/`hints_marker`
  (раньше назывались `second_level_qwen_md` / `second_level_marker_token`).

## TODO

- [ ] Добавить клиентов по итогам ресёрча: Claude Desktop, VS Code, Windsurf, Cline, Roo, Zed,
      Grok CLI, LM Studio, Goose, Continue, Warp (только проверенные пути!).
- [ ] Возможно, публикация на crates.io (сейчас приватная репа, потребление по git+ssh).
