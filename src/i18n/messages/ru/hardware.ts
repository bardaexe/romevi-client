import type en from "../en/hardware"
import type { Translation } from "../../types"

export default {
  "label": "Графические функции",
  "value": {
    "ready": "Есть",
    "missing": "Нет",
  },
  "ready": "Есть графические функции, нужные этой сборке",
  "unknown": "На этом ПК не удалось прочитать",
  "headline": "На этом ПК нет графической функции, нужной этой сборке",
  "need": {
    "mesh": "Нужна более новая видеокарта: GeForce GTX 16 или RTX, Radeon RX 6000, Intel Arc или новее",
    "driver": "Нужен более новый графический драйвер",
    "rebarCard": "Нужна GeForce RTX 30 или новее, ради Resizable BAR",
    "windows": "Нужны Windows 11 24H2 и Resizable BAR",
    "rebar": "Нужен Resizable BAR, включённый в BIOS компьютера",
  },
} satisfies Translation<typeof en>
