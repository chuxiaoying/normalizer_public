record Receipt(int amount) {
    Receipt(int amount) {
        this.amount = amount;
        this.amount += 1;
    }
}
class Demo {
    static int run(int amount) {
        return new Receipt(amount).amount();
    }
}
