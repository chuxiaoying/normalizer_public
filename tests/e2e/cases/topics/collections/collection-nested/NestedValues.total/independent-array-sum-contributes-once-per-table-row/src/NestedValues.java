class BillRow { int id; }

class NestedValues {
    static int total(int[] costs) {
        int batchCost;
        /* @normalizer-ir batchCost = sum from costs as item yield item */
        BillRow[] bills;
        /* @normalizer-ir bills = from bill as b yield { id: b.id } */
        int total;
        /* @normalizer-ir total = sum from bills as row yield batchCost */
        return total;
    }
}
