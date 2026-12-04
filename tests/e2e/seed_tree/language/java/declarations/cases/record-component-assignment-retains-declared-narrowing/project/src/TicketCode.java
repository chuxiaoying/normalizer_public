record LocalTicket(short suffix) {}
class TicketCode { static int readValid(int value) { return new LocalTicket(value).suffix(); } }
