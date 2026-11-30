class BillRow { int id; }
class NestedValues {
    static int perBill(int[] costs) {
        int batchCost;
        /* @normalizer-ir batchCost = sum from costs as item yield item */
        BillRow[] rows;
        /* @normalizer-ir rows = from bill as b yield { id: b.id } */
        int total;
        /* @normalizer-ir total = sum from rows as row yield batchCost */
        return total;
    }
    static int total(int[] costs, int[][] bill) { return perBill(costs); }
}
