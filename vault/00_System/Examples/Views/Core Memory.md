---
cssclasses: [aion-library]
---

# Core Memory

Keep lasting facts and working agreements here. Open a note to edit its properties.

```dataview
LIST
FROM "01_Core_Memory"
WHERE type = "core"
SORT choice(importance = "high", 0, choice(importance = "medium", 1, 2)) ASC, updated DESC
```

[[00_System/Examples/Example Dashboard|Dashboard]]   ·   [[00_System/Examples/Example Memory_Desktop.canvas|Canvas]]   ·   [[00_System/Examples/Example Guide|Guide]]
