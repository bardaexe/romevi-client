import { describe, expect, it } from "vitest"
import { besideInstall } from "./found-builds"

describe("besideInstall", () => {
  it("is the folder the player chose for the launcher", () => {
    expect(besideInstall("D:\\Downloads\\romevi", true)).toBe("D:\\Downloads")
    expect(besideInstall("D:\\Downloads\\romevi\\", true)).toBe("D:\\Downloads")
    expect(besideInstall("/home/p/games/romevi", true)).toBe("/home/p/games")
  })
  it("keeps a drive root whole", () => {
    expect(besideInstall("D:\\romevi", true)).toBe("D:\\")
  })
  it("is nothing for the default folder or none", () => {
    expect(besideInstall("C:\\Users\\p\\AppData\\Local\\romevi", false)).toBeNull()
    expect(besideInstall(undefined, true)).toBeNull()
    expect(besideInstall("romevi", true)).toBeNull()
  })
})
