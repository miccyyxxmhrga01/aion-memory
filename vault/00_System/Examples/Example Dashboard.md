---
cssclasses: [aion-desktop]
---

> [!aion-bar] Aion · Examples
> [[00_System/Examples/Example Guide|Guide]]   [[00_System/Dashboard|Shared memories]]   [[00_System/Examples/Example Guide#Add a memory|Add a memory]]

> [!aion-cortex] Memory shortcuts
> ![[00_System/Aion cortex.png|A glass head with a luminous brain]]
>
> [[00_System/Examples/Views/Core Memory|Core memory]]
> *Preferences & rules*
>
> [[00_System/Examples/Views/Active Projects|Active projects]]
> *Work in progress*
>
> [[00_System/Examples/Views/Recent Logs|Sessions]]
> *Decisions & handoffs*
>
> [[00_System/Examples/Example Memory_Desktop.canvas|Canvas]]
> *Visual overview*
>
> <label class="aion-pause"><input type="checkbox" aria-label="Pause animation"><span>Pause</span><span>Resume</span></label>

## Recent memories

```dataview
TABLE WITHOUT ID file.link AS "Memory", type AS "Kind", importance AS "Importance", dateformat(file.mtime, "dd LLL yyyy · HH:mm") AS "Last edit"
FROM "01_Core_Memory" OR "02_Episodic_Logs" OR "03_Entities"
WHERE type = "core" OR type = "episodic" OR type = "entity"
SORT file.mtime DESC, file.path ASC
LIMIT 10
```

## Priority memories

```dataview
TABLE WITHOUT ID file.link AS "Memory", file.etags AS "Tags", updated AS "Updated"
FROM "01_Core_Memory"
WHERE type = "core" AND importance = "high"
SORT updated DESC, file.name ASC
```

## Active entities by tag

```dataview
TABLE WITHOUT ID topic AS "Tag", rows.file.link AS "Active entities", length(rows) AS "Count"
FROM "03_Entities"
WHERE type = "entity" AND contains(file.etags, "#active")
FLATTEN choice(length(filter(file.etags, (t) => t != "#active")) = 0, list("Untagged"), filter(file.etags, (t) => t != "#active")) AS rawTopic
GROUP BY rawTopic AS topic
SORT topic ASC
```
