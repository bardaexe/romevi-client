import type en from "../en/hardware"
import type { Translation } from "../../types"

export default {
  "label": "Funkcje graficzne",
  "value": {
    "ready": "Gotowe",
    "missing": "Brak",
  },
  "ready": "Ma funkcje graficzne, których potrzebuje ta wersja",
  "unknown": "Nie odczytano na tym komputerze",
  "headline": "Temu komputerowi brakuje funkcji graficznej, której potrzebuje ta wersja",
  "need": {
    "mesh": "Wymaga nowszej karty graficznej: GeForce GTX 16 lub RTX, Radeon RX 6000, Intel Arc lub nowszej",
    "driver": "Wymaga nowszego sterownika graficznego",
    "rebarCard": "Wymaga karty GeForce RTX 30 lub nowszej, ze względu na Resizable BAR",
    "windows": "Wymaga Windows 11 24H2 i Resizable BAR",
    "rebar": "Wymaga Resizable BAR, włączonego w BIOS-ie komputera",
  },
} satisfies Translation<typeof en>
