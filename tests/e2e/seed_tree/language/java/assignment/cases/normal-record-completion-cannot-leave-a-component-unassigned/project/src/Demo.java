record Receipt(int amount, int fee) {
    Receipt(int amount, int fee) {
        this.amount = amount;
    }
}
class Demo {
    static int run(int amount) {
        return new Receipt(amount, 2).amount();
    }
}
