record Quote(int price, int total, boolean discount) {
    Quote(int price, int total, boolean discount) {
        this.discount = discount;
        if (discount) this.price = 4;
        else this.price = 8;
        this.total = this.price + total;
    }
}
class Demo {
    static int run(boolean discount) {
        return new Quote(50, 2, discount).total();
    }
}
