import { describe, it, expect } from "vitest"
import { useEditorHistory } from "./useEditorHistory"

describe("useEditorHistory", () => {
  it("starts with empty annotations, empty history, and index -1", () => {
    const { annotations, history, historyIndex, crop } = useEditorHistory()
    expect(annotations.value).toEqual([])
    expect(history.value).toEqual([])
    expect(historyIndex.value).toBe(-1)
    expect(crop.value).toBeNull()
  })

  it("pushHistory adds a snapshot and increments index", () => {
    const { annotations, history, historyIndex, pushHistory } = useEditorHistory()

    annotations.value = [{ id: "a1", tool: "arrow" } as any]
    pushHistory()

    expect(history.value).toHaveLength(1)
    expect(historyIndex.value).toBe(0)
    expect(history.value[0].annotations[0].id).toBe("a1")
  })

  it("undo returns true and restores the previous snapshot", () => {
    const { annotations, historyIndex, pushHistory, undo } = useEditorHistory()

    annotations.value = [{ id: "a1", tool: "arrow" } as any]
    pushHistory()
    annotations.value = [{ id: "a2", tool: "rect" } as any]
    pushHistory()

    const result = undo()

    expect(result).toBe(true)
    expect(historyIndex.value).toBe(0)
    expect(annotations.value).toHaveLength(1)
    expect(annotations.value[0].id).toBe("a1")
  })

  it("undo returns false when already at the first entry", () => {
    const { annotations, pushHistory, undo } = useEditorHistory()

    annotations.value = [{ id: "a1", tool: "arrow" } as any]
    pushHistory()

    const result = undo()
    expect(result).toBe(false)
  })

  it("redo returns true and moves index forward", () => {
    const { annotations, pushHistory, undo, redo } = useEditorHistory()

    annotations.value = [{ id: "a1", tool: "arrow" } as any]
    pushHistory()
    annotations.value = [{ id: "a2", tool: "rect" } as any]
    pushHistory()
    undo()

    const result = redo()
    expect(result).toBe(true)
    expect(annotations.value[0].id).toBe("a2")
  })

  it("redo returns false when already at the latest entry", () => {
    const { annotations, pushHistory, redo } = useEditorHistory()

    annotations.value = [{ id: "a1", tool: "arrow" } as any]
    pushHistory()

    expect(redo()).toBe(false)
  })

  it("resetHistory clears annotations, history, index and crop", () => {
    const { annotations, crop, history, historyIndex, pushHistory, resetHistory } =
      useEditorHistory()

    annotations.value = [{ id: "a1", tool: "arrow" } as any]
    crop.value = { x: 0, y: 0, width: 10, height: 10 }
    pushHistory()
    resetHistory()

    expect(annotations.value).toEqual([])
    expect(crop.value).toBeNull()
    expect(history.value).toEqual([])
    expect(historyIndex.value).toBe(-1)
  })

  it("knows whether there are edits the user has not kept", () => {
    const { annotations, hasUnsavedEdits, initHistory, markClean, pushHistory, undo, redo } =
      useEditorHistory()
    initHistory()
    expect(hasUnsavedEdits.value).toBe(false)

    annotations.value = [{ id: "a1", tool: "arrow" } as any]
    pushHistory()
    expect(hasUnsavedEdits.value).toBe(true)

    markClean()
    expect(hasUnsavedEdits.value).toBe(false)
    undo()
    expect(hasUnsavedEdits.value).toBe(true)
    redo()
    expect(hasUnsavedEdits.value).toBe(false)

    // Same position in the list, different edit.
    undo()
    annotations.value = [{ id: "a2", tool: "rect" } as any]
    pushHistory()
    expect(hasUnsavedEdits.value).toBe(true)
  })

  it("tells what is in the file apart from what was kept", () => {
    const history = useEditorHistory()
    const { crop, matchesFile, hasUnsavedEdits, initHistory, markClean, markWritten } = history
    const { pushHistory, undo, redo } = history
    initHistory()
    expect(matchesFile.value).toBe(true)

    crop.value = { x: 0, y: 0, width: 10, height: 10 }
    pushHistory()
    expect(matchesFile.value).toBe(false)

    // Copied and written: the file now has the crop.
    markWritten()
    expect(matchesFile.value).toBe(true)
    expect(hasUnsavedEdits.value).toBe(false)

    // Undo shows the untouched image, which is no longer the file.
    undo()
    expect(matchesFile.value).toBe(false)
    redo()
    expect(matchesFile.value).toBe(true)

    // Copied without writing: kept, but the file is still the old one.
    undo()
    markClean()
    expect(hasUnsavedEdits.value).toBe(false)
    expect(matchesFile.value).toBe(false)
  })

  it("initHistory creates the baseline history entry", () => {
    const { history, historyIndex, initHistory } = useEditorHistory()

    initHistory()

    expect(history.value).toHaveLength(1)
    expect(historyIndex.value).toBe(0)
  })

  it("pushHistory after undo truncates redo future", () => {
    const { annotations, history, pushHistory, undo } = useEditorHistory()

    annotations.value = [{ id: "a1", tool: "arrow" } as any]
    pushHistory()
    annotations.value = [{ id: "a2", tool: "rect" } as any]
    pushHistory()
    undo()

    annotations.value = [{ id: "a3", tool: "pen" } as any]
    pushHistory()

    expect(history.value).toHaveLength(2)
    expect(history.value[1].annotations[0].id).toBe("a3")
  })

  it("undoes a crop as its own step", () => {
    const { annotations, crop, pushHistory, undo, redo } = useEditorHistory()

    annotations.value = []
    pushHistory()

    crop.value = { x: 20, y: 10, width: 200, height: 100 }
    pushHistory()
    expect(crop.value).not.toBeNull()

    expect(undo()).toBe(true)
    expect(crop.value).toBeNull()

    expect(redo()).toBe(true)
    expect(crop.value).toEqual({ x: 20, y: 10, width: 200, height: 100 })
  })

  it("keeps snapshots independent of later mutations", () => {
    const { annotations, crop, pushHistory, undo } = useEditorHistory()

    annotations.value = [{ id: "a1", tool: "arrow" } as any]
    crop.value = { x: 0, y: 0, width: 100, height: 100 }
    pushHistory()

    // Mutate the live state after the snapshot was taken.
    annotations.value[0].id = "mutated"
    annotations.value.push({ id: "a2", tool: "rect" } as any)
    crop.value.width = 999

    // A new step, then undo back to the snapshot above.
    pushHistory()
    undo()

    expect(annotations.value).toHaveLength(1)
    expect(annotations.value[0].id).toBe("a1")
    expect(crop.value).toEqual({ x: 0, y: 0, width: 100, height: 100 })
  })
})
