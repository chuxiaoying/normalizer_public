class Label { Object mark; void update(Object data) { mark = data; } }
class Calculator { static int summarize() { Label label = new Label(); label.update("accepted"); return label.mark instanceof String ? 11 : 3; } }
