class OrderRow { String status; }
class Entry {
    static long run() {
        OrderRow[] orders;
        /* @normalizer-ir orders = from bill as b yield { status: b.status } */
        long count;
        /* @normalizer-ir count = count from orders as o where o.status == "A\\B\"C" */
        return count;
    }
}
