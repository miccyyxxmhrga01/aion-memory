---
cssclasses: [aion-library]
---

# Recent Logs

Review the last ten sessions and decisions.

```dataview
LIST
FROM "02_Episodic_Logs"
WHERE type = "episodic"
SORT updated DESC, file.mtime DESC
LIMIT 10
```

[[00_System/Examples/Example Dashboard|Dashboard]]   ·   [[00_System/Examples/Example Memory_Desktop.canvas|Canvas]]   ·   [[00_System/Examples/Example Guide|Guide]]
