import normalizer.intrinsics.N;

class OrderLabel {
    @N.Nullable String label;
}

class Inventory {
    static int countTagged(int[][] orders) {
        return countTableLabels();
    }

    static int countTableLabels() {
        OrderLabel[] rows;
        /* @normalizer-ir rows = from orders as item yield { label: item.label } */
        int tagged;
        /* @normalizer-ir tagged = count from rows as row yield row.label */
        return tagged;
    }
}
