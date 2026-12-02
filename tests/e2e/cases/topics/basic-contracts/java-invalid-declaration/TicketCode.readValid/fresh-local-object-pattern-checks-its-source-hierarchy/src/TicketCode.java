class Parent {} class Middle extends Parent {} class Child extends Middle {}
class TicketCode { static boolean readValid(int value) { Middle item = new Child(); return item instanceof Parent; } }
