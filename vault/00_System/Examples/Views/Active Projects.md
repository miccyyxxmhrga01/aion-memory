---
cssclasses: [aion-library]
---

# Active Projects

Keep both `active` and `project` in the tags while a project is underway.

```dataview
LIST
FROM "03_Entities"
WHERE type = "entity" AND contains(file.etags, "#project") AND contains(file.etags, "#active")
SORT updated DESC, file.name ASC
```

[[00_System/Examples/Example Dashboard|Dashboard]]   ·   [[00_System/Examples/Example Memory_Desktop.canvas|Canvas]]   ·   [[00_System/Examples/Example Guide|Guide]]
