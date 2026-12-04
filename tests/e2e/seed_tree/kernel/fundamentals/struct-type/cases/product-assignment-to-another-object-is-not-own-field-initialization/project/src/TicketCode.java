class Product<T> { static Product peer; T label; Product(T label) { peer.label = label; this.label = label; } }
class TicketCode { static int readValid(int value) { return value; } }
