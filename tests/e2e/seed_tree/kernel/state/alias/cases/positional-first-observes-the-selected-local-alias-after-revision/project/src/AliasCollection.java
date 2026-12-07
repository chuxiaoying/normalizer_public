import normalizer.intrinsics.N;

class AliasCollection {
    static int total(boolean useRevised, int beforeRevision, int revision, int standard) {
        int[] revised = {beforeRevision};
        int[] original = {standard};
        int[] selected = useRevised ? revised : original;
        if (useRevised) revised[0] = revision;
        int observed;
        /* @normalizer-ir observed = first from [0, N.length(selected)) as i
           yield selected[i] else 0 */
        return observed;
    }
}
