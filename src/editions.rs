use std::fs;
use std::path::{Path, PathBuf};

pub fn create_all_editions(root: &str) -> Result<(), String> {
    let editions: &[(&str, &str, &str, &str)] = &[
        (
            "router",
            "fn main() {\n    let route_ok = true;\n    shout(\"Co.NET Router firmware ready\");\n    if route_ok {\n        shout(\"Forwarding enabled\");\n    }\n}\n",
            "all:\n\tco compile src/main.co --target net --arch mips -o build/router\nclean:\n\trm -rf build/\nrun:\n\t./build/router\n.PHONY: all clean run\n",
            "# Router Edition\n\n```text\nmake && make run\n```\n",
        ),
        (
            "os-kernel",
            "fn main() {\n    let addr = 0x100000;\n    shout(\"Co.NET OS Kernel boot\");\n    shout(addr);\n}\n",
            "all:\n\tco compile src/main.co --target os --arch x86_64 -o build/kernel\nclean:\n\trm -rf build/\nrun:\n\t./build/kernel\n.PHONY: all clean run\n",
            "# OS Kernel Edition\n\n```text\nmake && make run\n```\n",
        ),
        (
            "iot-sensor",
            "fn main() {\n    let sample = 2048;\n    shout(\"IoT sensor node started\");\n    if sample > 1000 {\n        shout(\"Threshold exceeded\");\n    }\n}\n",
            "all:\n\tco compile src/main.co --target embedded --arch arm --chip stm32f103 -o build/sensor.bin\nclean:\n\trm -rf build/\n.PHONY: all clean\n",
            "# IoT Sensor Edition\n\n```text\nmake\n```\n",
        ),
        (
            "stm32-blink",
            "fn main() {\n    let ticks = 10;\n    loop 5 {\n        shout(\"STM32 LED toggle\");\n    }\n    shout(ticks);\n}\n",
            "all:\n\tco compile src/main.co --target embedded --arch arm --chip stm32f103 -o build/blink.bin\nclean:\n\trm -rf build/\nflash:\n\tmake all\n.PHONY: all clean flash\n",
            "# STM32 Blink Edition\n\n```text\nmake\nmake flash\n```\n",
        ),
        (
            "esp32-wifi",
            "fn main() {\n    let networks = 3;\n    shout(\"ESP32 WiFi Scanner\");\n    loop networks {\n        shout(\"Scanning AP...\");\n    }\n}\n",
            "all:\n\tco compile src/main.co --target embedded --arch xtensa --chip esp32 -o build/firmware.bin\nclean:\n\trm -rf build/\nflash:\n\tesptool.py --chip esp32 write_flash 0x10000 build/firmware.bin\n.PHONY: all clean flash\n",
            "# ESP32 WiFi Edition\n\n```text\nmake\n```\n",
        ),
        (
            "rpi-pico",
            "fn main() {\n    let value = 2500;\n    shout(\"Raspberry Pi Pico Example\");\n    if value > 2000 {\n        shout(\"LED HIGH\");\n    } else {\n        shout(\"LED LOW\");\n    }\n}\n",
            "all:\n\tco compile src/main.co --target embedded --arch arm --chip rp2040 -o build/firmware.bin\nclean:\n\trm -rf build/\n.PHONY: all clean\n",
            "# RPi Pico Edition\n\n```text\nmake\n```\n",
        ),
        (
            "web-server",
            "fn main() {\n    let port = 8080;\n    shout(\"Co.NET Web Server starting\");\n    shout(port);\n}\n",
            "all:\n\tco compile src/main.co --target net --arch x86_64 -o build/server\nclean:\n\trm -rf build/\nrun:\n\t./build/server\n.PHONY: all clean run\n",
            "# Web Server Edition\n\n```text\nmake && make run\n```\n",
        ),
        (
            "network-scanner",
            "fn main() {\n    let hosts = 254;\n    shout(\"Co.NET Network Scanner\");\n    loop 5 {\n        shout(\"Probing host...\");\n    }\n    shout(hosts);\n}\n",
            "all:\n\tco compile src/main.co --target net --arch x86_64 -o build/scanner\nclean:\n\trm -rf build/\nrun:\n\t./build/scanner\n.PHONY: all clean run\n",
            "# Network Scanner Edition\n\n```text\nmake && make run\n```\n",
        ),
        (
            "bootloader",
            "fn main() {\n    let entry = 0x1000;\n    shout(\"Co.OS Bootloader v1.0\");\n    shout(entry);\n}\n",
            "all:\n\tco compile src/main.co --target os --arch x86_64 -o build/boot.bin\nclean:\n\trm -rf build/\n.PHONY: all clean\n",
            "# Bootloader Edition\n\n```text\nmake\n```\n",
        ),
        (
            "driver-template",
            "fn main() {\n    let baud = 9600;\n    shout(\"Initializing device...\");\n    shout(baud);\n}\n",
            "all:\n\tco compile src/main.co --target os --arch x86_64 -o build/driver.bin\nclean:\n\trm -rf build/\n.PHONY: all clean\n",
            "# Driver Template Edition\n\n```text\nmake\n```\n",
        ),
    ];

    for (name, main_co, makefile, readme) in editions {
        let base: PathBuf = Path::new(root).join(name);
        fs::create_dir_all(base.join("src")).map_err(|e| e.to_string())?;
        fs::write(base.join("src/main.co"), main_co).map_err(|e| e.to_string())?;
        fs::write(base.join("Makefile"), makefile).map_err(|e| e.to_string())?;
        fs::write(base.join("README.md"), readme).map_err(|e| e.to_string())?;
    }

    Ok(())
}
