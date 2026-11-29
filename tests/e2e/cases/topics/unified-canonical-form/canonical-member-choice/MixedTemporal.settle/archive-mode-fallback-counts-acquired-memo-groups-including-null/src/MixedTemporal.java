import normalizer.intrinsics.N;

class ArchivedMemoRow { @N.Nullable String memo; }

class MixedTemporal {
    static int settle(int[] options, boolean includeArchive) {
        if (!includeArchive) return -1;
        ArchivedMemoRow[] snapshot;
        /* @normalizer-ir snapshot = from archived_memo as a yield { memo: a.memo } */
        int kinds;
        /* @normalizer-ir kinds = count groups from snapshot as row by row.memo */
        int selected;
        /* @normalizer-ir selected = choose from options else kinds */
        return selected;
    }
}
