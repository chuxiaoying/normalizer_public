record Receipt(int amount, int tax) {}
class TicketCode {
    static int readValid(int value) {
        Receipt receipt = new Receipt(value);
        return receipt.amount();
    }
}
