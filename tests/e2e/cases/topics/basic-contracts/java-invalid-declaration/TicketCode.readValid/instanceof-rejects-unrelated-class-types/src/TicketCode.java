class Receipt {}
class Voucher {}

class TicketCode {
    static boolean readValid(int value) {
        Receipt receipt = new Receipt();
        return receipt instanceof Voucher;
    }
}
