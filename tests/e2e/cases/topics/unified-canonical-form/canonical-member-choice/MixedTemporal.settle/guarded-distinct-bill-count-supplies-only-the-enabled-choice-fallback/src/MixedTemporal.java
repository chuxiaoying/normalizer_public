class Bill { int id; }
class MixedTemporal {
    static int settle(int[] options, boolean enabled) {
        int backup = 3;
        if (enabled) {
            Bill[] open;
            /* @normalizer-ir open = from open_bill as o yield { id: o.id } */
            Bill[] paid;
            /* @normalizer-ir paid = from paid_bill as p yield { id: p.id } */
            int computed;
            /* @normalizer-ir computed = count distinct union open.id, paid.id */
            backup = computed;
        }
        int selected;
        /* @normalizer-ir selected = choose from options else backup */
        return selected;
    }
}
