import normalizer.intrinsics.N;
class MixedTemporal {
    static int settle(int[] options, String status) {
        Bill[] rows;
        /* @normalizer-ir rows = from bill as b yield { label: "present" } */
        int total;
        /* @normalizer-ir total = count from rows as r where status == "OPEN" */
        int selected;
        /* @normalizer-ir selected = choose from options else total */
        return selected;
    }
}
class Bill { @N.Nullable String label; }
