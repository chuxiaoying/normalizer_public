class Receipt {
    int amount;
    Receipt(int amount, int tax) { this.amount = amount + tax; }
}
class TicketCode {
    static int readValid(int value) {
        Receipt receipt = new Receipt(value);
        return receipt.amount;
    }
}
