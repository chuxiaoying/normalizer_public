record Receipt(int amount) {
    Receipt(int amount) {
        this.amount += amount;
    }
}
class Demo {
    static int run(int amount) {
        return new Receipt(amount).amount();
    }
}
