// Command codec speaks a private length-prefixed protocol to its Rust parent.
// It never reads paths, starts a server, touches game memory or saves files.
package main

import (
	"bufio"
	"encoding/binary"
	"encoding/json"
	"fmt"
	"io"
	"os"
	st "replaystudio/internal/sendtables"
	"runtime"
)

type edit struct {
	Team int
	Item int
	st.Selection
}
type request struct {
	Player  string
	Changes []edit
}
type response struct {
	Error string     `json:"error,omitempty"`
	Info  *st.Replay `json:"info,omitempty"`
	Size  int        `json:"size,omitempty"`
	Phase int        `json:"phase,omitempty"`
}

func run(in io.Reader, out io.Writer) error {
	send := json.NewEncoder(out)
	var size uint64
	if err := binary.Read(in, binary.LittleEndian, &size); err != nil {
		return err
	}
	if size > 768<<20 || size < 17 {
		return fmt.Errorf("invalid demo length")
	}
	data := make([]byte, int(size))
	if _, err := io.ReadFull(in, data); err != nil {
		return err
	}
	info, err := st.Inspect(data, func(v int) {
		if v%4 == 0 {
			send.Encode(response{Phase: v + 1})
		}
	})
	if err != nil {
		return send.Encode(response{Error: err.Error()})
	}
	if err = send.Encode(response{Info: info}); err != nil {
		return err
	}
	runtime.GC()
	scan := bufio.NewScanner(in)
	scan.Buffer(nil, 1<<20)
	for scan.Scan() {
		var q request
		if json.Unmarshal(scan.Bytes(), &q) != nil {
			send.Encode(response{Error: "无法解析导出指令"})
			continue
		}
		edits := map[st.Slot]st.Selection{}
		for _, e := range q.Changes {
			edits[st.Slot{Team: e.Team, Item: e.Item}] = e.Selection
		}
		b, e := st.ExportReplay(data, info, q.Player, edits, func(n int) { send.Encode(response{Phase: n}) })
		if e != nil {
			send.Encode(response{Error: e.Error()})
			continue
		}
		if err = send.Encode(response{Size: len(b)}); err != nil {
			return err
		}
		if _, err = out.Write(b); err != nil {
			return err
		}
		runtime.GC()
	}
	return scan.Err()
}
func main() {
	output := os.Stdout
	if err := run(os.Stdin, output); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
