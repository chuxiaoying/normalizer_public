record Invoice(boolean waive, int fee) {
    Invoice(boolean waive, int fee) {
        this.waive = waive;
        if (waive) {
            this.fee = 0;
            return;
        }
        this.fee = fee;
    }
}
class Demo {
    static int run(boolean waive, int fee) {
        return new Invoice(waive, fee).fee();
    }
}
