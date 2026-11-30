class BillRow { int id; }

class NestedValues {
    static int total(boolean addBonus, int bonus) {
        BillRow[] bills;
        /* @normalizer-ir bills = from bill as b yield { id: b.id } */
        int total;
        /* @normalizer-ir total = sum from bills as row yield row.id */
        if (addBonus) return total + bonus;
        return total;
    }
}
