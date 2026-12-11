import { describe, expect, it } from "vitest"
import { besideInstall } from "./found-builds"

describe("besideInstall", () => {
  it("is the folder the player chose for the launcher", () => {
    expect(besideInstall("D:\\Downloads\\LeonidaMP", true)).toBe("D:\\Downloads")
    expect(besideInstall("D:\\Downloads\\LeonidaMP\\", true)).toBe("D:\\Downloads")
    expect(besideInstall("/home/p/games/LeonidaMP", true)).toBe("/home/p/games")
  })
  it("keeps a drive root whole", () => {
    expect(besideInstall("D:\\LeonidaMP", true)).toBe("D:\\")
  })
  it("is nothing for the default folder or none", () => {
    expect(besideInstall("C:\\Users\\p\\AppData\\Local\\LeonidaMP", false)).toBeNull()
    expect(besideInstall(undefined, true)).toBeNull()
    expect(besideInstall("LeonidaMP", true)).toBeNull()
  })
})
