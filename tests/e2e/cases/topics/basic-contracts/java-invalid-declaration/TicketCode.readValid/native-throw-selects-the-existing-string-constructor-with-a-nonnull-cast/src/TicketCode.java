class TicketCode { static int readValid(int value) { try { throw new IllegalArgumentException((String) "bad"); } catch (IllegalArgumentException ex) { return value; } } }
