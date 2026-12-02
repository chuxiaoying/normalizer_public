class TicketCode { static class Holder {} static int readValid(int value) { try { return value; } catch (Holder ex) { return -1; } } }
