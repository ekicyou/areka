local REG = require("pasta.shiori.event.register")
local RES = require("pasta.shiori.res")

local function data(act)
    return {
        ["X-MCP-PassThru-Result"] = "受け取った値=" .. (act.req.dic["X-MCP-PassThru-Command"] or "(なし)"),
        ["X-SSTP-PassThru-Hidden"] = "返らないはず",
    }
end

REG.OnMcpProbeData = function(act) return RES.no_content(data(act)) end
REG.OnMcpProbeTalk = function(act) return RES.ok("\\0データも返すよ。\\e", data(act)) end
REG.OnMcpProbeError = function(act) return RES.err("probe", data(act)) end
