---
cssclasses: [aion-library]
---

# Using the example vault

[[00_System/Examples/Example Dashboard|Dashboard]]   ·   [[00_System/Examples/Example Memory_Desktop.canvas|Canvas]]   ·   [[00_System/Examples/Example Guide|Guide]]

## Getting started

Open this folder as an Obsidian vault. Go to **Settings → Community plugins → Browse**, find **Dataview** by Michael Brenan, install it and enable it. Use **Reading view** on the [[00_System/Examples/Example Dashboard|Example Dashboard]]. The tables use Dataview's query language. JavaScript queries can stay off.

Explore the linked example through [[Night Atlas]], [[2026-12-16 Pilot site decision]] and [[Review preferences]]. These three notes describe a fictional project. You can remove them from the file explorer after trying the system.

## Add a memory

1. Right-click the destination folder and choose **New note**. Give the note a short, unique name. Keep it directly in that folder.
2. From the command palette, run **Templates: Insert template** and choose the matching template. The included configuration points the Templates core plugin to `00_System/Templates`.
3. Fill in the body. Type `[[` to link an existing note. Change tags and importance in Properties.
4. When you edit an existing note by hand, set `updated` to today's date. Preserve `created` and `id`. The recent list follows the file's last edit time.

| Folder | Template | Use for |
| --- | --- | --- |
| 01_Core_Memory | Core | Preferences, identity and lasting rules |
| 02_Episodic_Logs | Episodic | A dated summary or decision |
| 03_Entities | Entity | A project, person or tool |

Set **importance** to `high` to pin a core note on the dashboard. Give active entities the `active` tag and add categories such as `project`, `person` or `tool`. Remove `active` to retire an entity. Each category gets its own row. An entity with only `active` appears under **Untagged**.

## Using an assistant

Ask the assistant to search before writing. When updating, it should read the note first, then provide the full new body, tags and links. Save a separate note for each distinct memory. Only the three memory folders are available through the bridge.

## Viewing the desktop

Open [[00_System/Examples/Example Memory_Desktop.canvas|Memory Desktop]] for a visual overview. Its three file cards show live lists. Use the links inside each card to open the underlying notes. The Canvas, templates, this guide and the dashboard are system files.
