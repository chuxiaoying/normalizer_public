class Bill { int price; int id; }
class BillEntry {
    static int firstPrice() {
        Bill[] entries;
        /* @normalizer-ir entries = from bills as b yield { id: b.id, price: b.price } */
        int selected;
        /* @normalizer-ir selected = first from entries as row where row.price > 0 order by row.id yield row.price else 0 */
        return selected;
    }
    static int run(int[] bills) {
        int first = firstPrice();
        int next = firstPrice();
        return next - first;
    }
}
