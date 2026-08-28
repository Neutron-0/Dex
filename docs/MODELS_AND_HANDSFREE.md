# DEX — Local Model Management & Hands-Free Listening

> **Specification**: Revision 4.0 (Authoritative Release)  
> **Subsystem**: `src-tauri/src/models/`, `src/features/models/`  

---

## 1. Streaming Download & Model Lifecycle

```mermaid
sequenceDiagram
    autonumber
    actor User as User
    participant UI as ModelManagerView.tsx
    participant IPC as Tauri Command Bridge
    participant Manager as ModelManager
    participant HTTP as reqwest HTTP Stream
    participant Zip as zip::ZipArchive
    participant Disk as Local Storage (models/)

    User->>UI: Click "Download Model" (e.g. Vosk Small)
    UI->>IPC: download_model(model_id)
    IPC->>Manager: start_download(model_id, progress_cb)
    Manager->>HTTP: GET model.download_url
    HTTP-->>Manager: Response Stream (Content-Length)
    
    loop Stream Chunks
        HTTP->>Manager: Chunk Bytes
        Manager->>Disk: Write to models/<name>.download
        Manager-->>IPC: Emit models:download_progress (Percent, Bytes)
        IPC-->>UI: Update Progress Bar in Real-Time
    end

    alt Is ZIP Archive
        Manager->>Zip: Extract zip entries into models/<name>/
        Zip->>Disk: Write Extracted Files
        Manager->>Disk: Delete temp .download file
    else Direct Binary
        Manager->>Disk: Rename .download to final filename
    end

    Manager-->>UI: Model Status -> Installed
    User->>UI: Click "Warmup / Activate"
    UI->>IPC: set_active_model(model_id)
    IPC->>Manager: Switch Active ASR Model Engine
```
