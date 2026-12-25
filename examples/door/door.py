import json


class Door:
    def __init__(self, log, name):
        self.state, self.log, self.name = "closed", log, name
        self.write("INIT", self.state)

    def write(self, event, after):
        line = {"machine": "door_life", "instance": self.name, "state": self.state, "event": event, "next": after}
        self.log.write(json.dumps(line) + "\n")
        self.state = after

    def unlatch(self):
        self.write("unlatch", "open")

    def shut(self):
        self.write("shut", "closed")

    def bolt(self):
        self.write("bolt", "locked")


with open("door.jsonl", "w") as log:
    log.write("# fair-trace 1\n")
    front = Door(log, "front")
    front.unlatch()
    front.shut()
    front.bolt()
