window.DIAGRAM_CATALOG = {
    gridSize: 10,
    viewport: { width: 1920, height: 1080 },
    symbols: {
        "sym-pumpe": { label: "Pumpe", width: 50, height: 50, ports: [{ id: "w", x: -30, y: 0, dir: "W" }, { id: "e", x: 30, y: 0, dir: "E" }] },
        "sym-ventilator": { label: "Ventilator", width: 50, height: 50, ports: [{ id: "n", x: 0, y: -30, dir: "N" }, { id: "s", x: 0, y: 30, dir: "S" }] },
        "sym-verdichter": { label: "Verdichter", width: 50, height: 40, ports: [{ id: "w", x: -30, y: 0, dir: "W" }, { id: "e", x: 30, y: 0, dir: "E" }] },
        "sym-ventil": { label: "Ventil", width: 50, height: 30, ports: [{ id: "w", x: -30, y: 0, dir: "W" }, { id: "e", x: 30, y: 0, dir: "E" }] },
        "sym-mv": { label: "Magnetventil", width: 30, height: 40, ports: [{ id: "s", x: 0, y: 10, dir: "S" }] },
        "sym-antrieb": { label: "Antrieb (oben)", width: 30, height: 40, ports: [{ id: "s", x: 0, y: 10, dir: "S" }] },
        "sym-antrieb-r": { label: "Antrieb (rechts)", width: 40, height: 30, ports: [{ id: "w", x: -10, y: 0, dir: "W" }] },
        "sym-vessel": { label: "Behälter", width: 130, height: 100, ports: [{ id: "n", x: 0, y: -50, dir: "N" }, { id: "s", x: 0, y: 50, dir: "S" }, { id: "w", x: -70, y: 0, dir: "W" }, { id: "e", x: 70, y: 0, dir: "E" }] },
        "sym-istwert": { label: "Wertanzeige", width: 120, height: 30, ports: [] },
        "sym-alarm-badge": { label: "Alarm-Badge (A)", width: 30, height: 30, ports: [] }
    }
};